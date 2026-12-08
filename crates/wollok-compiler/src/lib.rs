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
  let builtins_scope = Scope::from_tokens("<builtins>", TokenStream::new(&builtins_src))
    .expect("lexical error in builtins");
  let scope: Vec<Stmt> = builtins_scope.iter().chain(scope.iter()).cloned().collect();

  let class_like_items: Vec<ClassLike> = scope
    .iter()
    .filter_map(|stmt| match stmt {
      Stmt::Item(Item::Class(class)) => Some(ClassLike::Class(class)),
      Stmt::Item(Item::Object(object)) => Some(ClassLike::Object(object)),
      _ => None,
    })
    .collect();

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
        && prefixed.prefix == Prefix::Native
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
      object_vtable = vtable.clone();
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

#[cfg(test)]
mod tests {
  use super::*;
  use wollok_ast::ast::Scope;
  use wollok_lexer::lexer::TokenStream;
  use wollok_vm::value::Value;
  use wollok_vm::vm::Vm;

  fn compile_source(src: &str) -> (Compiled, Vm) {
    let scope = Scope::from_tokens("test", TokenStream::new(src)).expect("lex");
    let mut vm = Vm::new();
    let compiled = compile(&scope, &vm.builtin_sources, &vm.natives).expect("compilation failed");
    vm.load(&compiled.program);
    (compiled, vm)
  }

  #[test]
  fn top_level_arithmetic_send_and_literal_flow() {
    // No native Int dispatch yet, so this only proves the "then" branch
    // (a literal) round-trips through compile -> run.
    let (compiled, mut vm) = compile_source("if (true) 111 else 222");
    let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
    assert_eq!(result.as_int(), Some(111));
  }

  #[test]
  fn class_with_field_get_set_via_self_sends() {
    let (compiled, mut vm) = compile_source(
      r"
            class Counter {
                let value = 0
                method setValue(v) { value = v }
                method value() = value
            }

            let c = new Counter()
            c.setValue(42)
            c.value()
            ",
    );
    let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
    assert_eq!(result.as_int(), Some(42));
  }

  #[test]
  fn new_instance_runs_field_initializers() {
    let (compiled, mut vm) = compile_source(
      r"
            class Point {
                let x = 3
                method x() = x
            }

            let p = new Point()
            p.x()
            ",
    );
    let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
    assert_eq!(
      result.as_int(),
      Some(3),
      "field initializer must have run on `new`, not left the field Null"
    );
  }

  #[test]
  fn singleton_object_field_initializer_runs_before_first_use() {
    let (compiled, mut vm) = compile_source(
      r#"
            object pepita {
              const name = "pepita"

              method saludar() {
                return name
              }
            }

            pepita.saludar()
            "#,
    );
    let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
    let str_idx = result.as_str_idx().expect("expected a Str value");
    assert_eq!(vm.strings.get(str_idx), "pepita");
  }

  #[test]
  fn undefined_name_is_a_compile_error_not_a_panic() {
    let scope = Scope::from_tokens("test", TokenStream::new("nope")).expect("lex");
    let Err(err) = compile(&scope, &[], &NativeTable::default()) else {
      panic!("expected a compile error");
    };
    assert_eq!(err, CompileError::UndefinedName("nope".to_string()));
  }

  #[test]
  fn singleton_object_method_call_returns_a_string_literal() {
    let (compiled, mut vm) = compile_source(
      r#"
            object pepita {
              property name = "pepita"

              method saludar() {
                return "hola, soy pepita!"
              }
            }

            pepita.saludar()
            "#,
    );
    let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
    let str_idx = result.as_str_idx().expect("expected a Str value");
    assert_eq!(vm.strings.get(str_idx), "hola, soy pepita!");
  }
}
