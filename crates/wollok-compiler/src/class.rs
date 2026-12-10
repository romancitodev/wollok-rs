//! Classes and singleton objects.

use hashbrown::HashMap;
use wollok_ast::item::{Item, ItemClass, ItemMethod, ItemObject, ItemProperty};
use wollok_vm::{
  bytecode::{GlobalIdx, Instr, MethodNameIdx, SlotIdx},
  dispatch::MethodRef,
  heap::{ClassId, FieldIdx},
  method::Method,
  native::NativeTable,
  program::Program,
};

use crate::{error::CompileError, expr::MethodCompiler};

pub(crate) struct ClassInfo {
  pub(crate) id: ClassId,
  pub(crate) fields: Vec<String>,
}

/// A `class` and a singleton `object` compile the same way (fields +
/// methods, no superclass/mixin linearization yet) — this just picks
/// which `Item` field to read.
pub(crate) enum ClassLike<'a> {
  Class(&'a ItemClass),
  Object(&'a ItemObject),
}

impl<'a> ClassLike<'a> {
  pub(crate) fn name(&self) -> &'a str {
    match self {
      ClassLike::Class(c) => &c.name,
      ClassLike::Object(o) => &o.name,
    }
  }

  pub(crate) fn body(&self) -> &'a [Item] {
    match self {
      ClassLike::Class(c) => &c.body,
      ClassLike::Object(o) => &o.body,
    }
  }

  pub(crate) fn is_object(&self) -> bool {
    matches!(self, ClassLike::Object(_))
  }

  pub(crate) fn parent(&self) -> Result<Option<&str>, CompileError> {
    let Self::Class(c) = self else {
      return Ok(None);
    };
    match c.superclass.as_deref() {
      None => Ok(None),
      Some([superclass]) => Ok(Some(superclass)),
      _ => Err(CompileError::Unsupported(
        "more than a superclass is not supported, try using mixins instead.".to_owned(),
      )),
    }
  }
}

/// First pass: assigns every class/object a `ClassId` (matching the order
/// `Program::classes.define` will later be called in — see the
/// `debug_assert_eq!` in [`crate::compile`]), records its field names in declaration
/// order, and reserves a global slot for every singleton `object` — all
/// before any method body gets compiled, so bodies can forward-reference
/// classes/objects declared later in the file.
pub(crate) fn collect_classes_into(
  items: &[ClassLike],
  classes: &mut HashMap<String, ClassInfo>,
) -> Result<HashMap<String, GlobalIdx>, CompileError> {
  let mut globals = HashMap::new();
  for (i, item) in items.iter().enumerate() {
    let name = item.name();
    if classes.contains_key(name) {
      return Err(CompileError::DuplicateClass(name.to_string()));
    }

    // Collecting the parent fields before adding the current class's fields
    let mut fields = item
      .parent()?
      .map(|p| classes[p].fields.clone())
      .unwrap_or_default();

    // Only taking the fields, not the methods.
    fields.extend(item.body().iter().filter_map(|i| match i {
      Item::Const(c) => Some(c.name.clone()),
      Item::Let(l) => Some(l.name.clone()),
      Item::Property(p) => Some(p.name.clone()),
      _ => None,
    }));
    classes.insert(
      name.to_owned(),
      ClassInfo {
        id: ClassId(u32::try_from(i).unwrap()),
        fields,
      },
    );
    if item.is_object() {
      let slot = GlobalIdx(u32::try_from(globals.len()).unwrap());
      globals.insert(name.to_owned(), slot);
    }
  }
  Ok(globals)
}

pub fn compile_property(
  prop: &ItemProperty,
  info: &ClassInfo,
  program: &mut Program,
  vtable: &mut HashMap<MethodNameIdx, MethodRef>,
) {
  let getter_intern = program.selectors.intern(&prop.name, 0);
  let Some(idx) = info.fields.iter().position(|f| f == &prop.name) else {
    panic!("field not found: {}", prop.name);
  };
  let field = FieldIdx(u32::try_from(idx).unwrap());

  let getter = program.methods.define(Method::new(
    getter_intern,
    0,
    0,
    vec![Instr::LoadField(field), Instr::Return],
  ));
  vtable.insert(getter_intern, getter);

  if !prop.readonly {
    let setter_intern = program.selectors.intern(&format!("{}=", prop.name), 1);
    let setter = program.methods.define(Method::new(
      setter_intern,
      1,
      0,
      vec![
        Instr::LoadLocal(SlotIdx(0)),
        Instr::StoreField(field),
        Instr::PushNull,
        Instr::Return,
      ],
    ));
    vtable.insert(setter_intern, setter);
  }
}

/// Compiles a class/object's field initializers into a zero-arg
/// constructor method, run by `NewInstance` on the freshly allocated
/// instance (`self` = the new object) before it's returned. `None` when
/// there are no fields to initialize.
pub(crate) fn compile_ctor(
  item: &ClassLike,
  info: &ClassInfo,
  classes: &HashMap<String, ClassInfo>,
  globals: &HashMap<String, GlobalIdx>,
  program: &mut Program,
) -> Result<Option<MethodRef>, CompileError> {
  if info.fields.is_empty() {
    return Ok(None);
  }

  let mut mc = MethodCompiler::new(program, classes, globals, Some(info), 0);

  let mut field_idx = 0u32;
  for member in item.body() {
    let init_expr = match member {
      Item::Const(c) => &c.expr,
      Item::Let(l) => &l.expr,
      Item::Property(p) => &p.expr,
      _ => continue,
    };
    mc.compile_expr(init_expr)?;
    mc.emit(Instr::StoreField(FieldIdx(field_idx)));
    field_idx += 1;
  }
  mc.emit(Instr::PushNull);
  mc.emit(Instr::Return);
  let extra_locals = mc.next_slot;
  let code = mc.code;

  // Bracketed, arity-0 synthetic name: no user selector can ever collide
  // with it (Wollok identifiers don't contain `<`/`:`/`>`).
  let selector = program
    .selectors
    .intern(&format!("<init:{}>", item.name()), 0);
  Ok(Some(program.methods.define(Method {
    selector,
    arity: 0,
    extra_locals,
    code,
  })))
}

pub fn param_count(method: &ItemMethod) -> Result<u8, CompileError> {
  u8::try_from(method.signature.params.len())
    .map_err(|_| CompileError::Unsupported("more than 255 params".to_string()))
}

pub(crate) fn link_native(
  class_name: &str,
  class_id: ClassId,
  method: &ItemMethod,
  natives: &NativeTable,
  program: &mut Program,
  vtable: &mut HashMap<MethodNameIdx, MethodRef>,
  variadics: &mut Vec<(ClassId, String, u32)>,
) -> Result<(), CompileError> {
  let arity = param_count(method)?;
  let native = natives
    .find(class_name, &method.signature.ident, arity)
    .ok_or_else(|| {
      CompileError::MissingNative(format!("{}.{}/{arity}", class_name, method.signature.ident))
    })?;
  let selector = program.selectors.intern(&method.signature.ident, arity);
  vtable.insert(selector, MethodRef::Native(native));
  if natives.is_variadic(native) {
    variadics.push((class_id, method.signature.ident.clone(), native));
  }
  Ok(())
}

pub(crate) fn compile_method(
  method: &ItemMethod,
  info: &ClassInfo,
  classes: &HashMap<String, ClassInfo>,
  globals: &HashMap<String, GlobalIdx>,
  program: &mut Program,
  vtable: &mut HashMap<MethodNameIdx, MethodRef>,
) -> Result<(), CompileError> {
  // Abstract methods have no body.
  let Some(body) = &method.body else {
    return Ok(());
  };
  let arity = param_count(method)?;

  let mut mc = MethodCompiler::new(program, classes, globals, Some(info), u32::from(arity));
  for (i, param) in method.signature.params.iter().enumerate() {
    mc.locals
      .insert(param.name.clone(), SlotIdx(u32::try_from(i).unwrap()));
  }
  mc.compile_block(&body.stmts)?;
  mc.emit(Instr::Return);
  let extra_locals = mc.next_slot - u32::from(arity);
  let code = mc.code;

  let selector = program.selectors.intern(&method.signature.ident, arity);
  let method_ref = program
    .methods
    .define(Method::new(selector, arity, extra_locals, code));
  vtable.insert(selector, method_ref);
  Ok(())
}
