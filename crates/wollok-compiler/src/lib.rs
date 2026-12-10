//! AST (`wollok-ast`) -> bytecode (`wollok-vm`) compiler.
//!
//! Scope, matched to what the VM can actually execute today (see
//! `docs/vm-design.md`): classes and singleton `object`s with fields and
//! methods (field initializers run as a synthesized constructor — see
//! `compile_ctor`), `new`, field/global access and assignment, locals,
//! `if`, `return`, message sends (including operators, compiled as sends),
//! string/number/boolean literals, and top-level statements run as an
//! implicit `main` method.
//!
//! Not supported yet, because the VM has no instructions for them:
//! arrays/sets, closures, try/catch, `super`, and `new`-call constructor
//! arguments (still discarded — only the zero-arg field initializers run).
//! See `docs/backlog.md` for what's next and why.

mod class;
mod error;
mod expr;

use hashbrown::HashMap;

use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, Prefix},
};
use wollok_lexer::lexer::TokenStream;
use wollok_vm::{
  bytecode::{GlobalIdx, Instr},
  dispatch::MethodRef,
  heap::classes::{self, OBJECT},
  method::Method,
  native::NativeTable,
  program::Program,
};

use crate::{
  class::{
    ClassInfo, ClassLike, collect_classes_into, compile_ctor, compile_method, compile_property,
    link_native,
  },
  expr::MethodCompiler,
};

pub use crate::error::CompileError;

pub struct Compiled {
  pub program: Program,
  /// Every top-level statement (outside a class), run in order as a
  /// zero-arg method; its result is the last expression's value.
  pub main: MethodRef,
}

/// Compiles a parsed `Scope`, after `builtins`, into a runnable `Program`.
/// Call `Vm::load` before running it.
///
/// # Errors
/// If `scope` uses AST shapes not supported yet, an undefined name, or a
/// duplicate class/object name.
///
/// # Panics
/// If the builtins fail to lex, or a method has more than `u32::MAX` params.
pub fn compile(
  scope: &Scope,
  builtins: &[&str],
  natives: &NativeTable,
) -> Result<Compiled, CompileError> {
  // Builtins (console, ...) compile like ordinary user source, just
  // parsed first so their objects come before the user's own.

  let builtins_src = builtins.join("\n");
  let builtins_scope = Scope::from_tokens(&builtins_src, TokenStream::new(&builtins_src))
    .expect("lexical error in builtins");
  let scope: Vec<Stmt> = builtins_scope.iter().chain(scope.iter()).cloned().collect();

  let mut class_like_items: Vec<ClassLike> = scope
    .iter()
    .filter_map(|stmt| match stmt {
      Stmt::Item(Item::Class(class)) => Some(ClassLike::Class(class)),
      Stmt::Item(Item::Object(object)) => Some(ClassLike::Object(object)),
      _ => None,
    })
    .collect();

  let by_name: HashMap<&str, &ClassLike> = class_like_items.iter().map(|c| (c.name(), c)).collect();
  let mut depths = HashMap::new();
  for item in &class_like_items {
    let mut cur = item;
    let mut depth = 0;
    while cur.name() != "Object" {
      depth += 1;
      if depth > by_name.len() {
        return Err(CompileError::Unsupported(
          "cyclic class hierarchy".to_string(),
        ));
      }
      let Some(parent) = cur.parent()? else { break }; // implicit object.
      cur = by_name
        .get(parent)
        .ok_or_else(|| CompileError::UndefinedName(parent.to_string()))?;
    }
    depths.insert(item.name(), depth);
  }
  drop(by_name);
  class_like_items.sort_by_key(|c| depths[c.name()]);

  let mut program = Program::default();
  let mut classes = HashMap::new();
  let mut variadics = Vec::new();

  let globals = collect_classes_into(&class_like_items, &mut classes)?;

  program.globals = u32::try_from(globals.len()).unwrap();

  let mut object_vtable = HashMap::new();

  for item in &class_like_items {
    let info = &classes[item.name()];
    let mut vtable = object_vtable.clone();

    for member in item.body() {
      if let Item::Property(prop) = member {
        compile_property(prop, info, &mut program, &mut vtable);
        continue;
      }

      let method_item = match member {
        Item::Method(m) => m,
        Item::PrefixedMethod(prefixed) => &prefixed.method,
        Item::Const(_) | Item::Let(_) => continue,
        other => {
          return Err(CompileError::Unsupported(format!(
            "item inside a class/object body: {other:?}"
          )));
        }
      };
      if let Item::PrefixedMethod(prefixed) = member
        && matches!(prefixed.prefix, Prefix::Native | Prefix::OverrideNative)
      {
        link_native(
          item.name(),
          info.id,
          method_item,
          natives,
          &mut program,
          &mut vtable,
          &mut variadics,
        )?;
        continue;
      }
      compile_method(
        method_item,
        info,
        &classes,
        &globals,
        &mut program,
        &mut vtable,
      )?;
    }

    let ctor = compile_ctor(item, info, &classes, &globals, &mut program)?;

    if info.id == OBJECT && !builtins.is_empty() {
      object_vtable.clone_from(&vtable);
    }

    let class_id = program.classes.define(
      item.name().to_owned(),
      u32::try_from(info.fields.len()).unwrap(),
      ctor,
      vtable,
    );
    debug_assert_eq!(
      class_id, info.id,
      "classes/objects must be compiled in the same order collect_classes_into assigned ids in"
    );
  }

  if !builtins.is_empty() {
    for (id, name) in classes::ALL {
      assert_eq!(program.classes.name_of(id), name, "core.wlk order changed");
    }
  }

  let main = compile_main(&scope, &class_like_items, &classes, &globals, &mut program)?;

  for (class, name, idx) in &variadics {
    for (selector, _) in program.selectors.named(name) {
      program
        .classes
        .insert(*class, selector, MethodRef::Native(*idx));
    }
  }

  Ok(Compiled { program, main })
}

/// Instantiates every singleton, then runs the top-level statements.
fn compile_main(
  scope: &[Stmt],
  class_like_items: &[ClassLike],
  classes: &HashMap<String, ClassInfo>,
  globals: &HashMap<String, GlobalIdx>,
  program: &mut Program,
) -> Result<MethodRef, CompileError> {
  let top_level: Vec<Stmt> = scope
    .iter()
    .filter(|stmt| !matches!(stmt, Stmt::Item(Item::Class(_) | Item::Object(_))))
    .cloned()
    .collect();

  let mut mc = MethodCompiler::new(program, classes, globals, None, 0);

  // Singletons are instantiated once, before any user code runs, and
  // bound to their reserved global slot — in file order.
  for item in class_like_items {
    if !item.is_object() {
      continue;
    }
    let info = &classes[item.name()];
    let slot = globals[item.name()];
    mc.emit(Instr::NewInstance {
      class: info.id,
      arg_count: 0,
    });
    mc.emit(Instr::StoreGlobal(slot));
  }

  mc.compile_block(&top_level)?;
  mc.emit(Instr::Return);
  let extra_locals = mc.next_slot;
  let code = mc.code;

  let main_selector = program.selectors.intern("main", 0);
  Ok(
    program
      .methods
      .define(Method::new(main_selector, 0, extra_locals, code)),
  )
}
