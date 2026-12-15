//! Classes and singleton objects.

use hashbrown::HashMap;
use wollok_ast::{
  expr::SpannedExpr,
  item::{Item, ItemClass, ItemMethod, ItemObject, ItemProperty, Prefix, SpannedItem},
};
use wollok_vm::{
  bytecode::{GlobalIdx, Instr, InstrIdx, MethodNameIdx, SlotIdx},
  dispatch::MethodRef,
  heap::{ClassId, FieldIdx},
  method::Method,
  native::NativeTable,
  program::Program,
};

use tracing::info;

use crate::{error::CompileError, expr::MethodCompiler};

const MAX_FIELDS: u32 = 63;

#[derive(Debug)]
pub(crate) struct ClassInfo<'a> {
  pub(crate) id: ClassId,
  /// Inherited first, each with its initializer.
  pub(crate) fields: Vec<Field<'a>>,
  pub(crate) init_arity: Option<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct Field<'f> {
  pub(crate) name: &'f str,
  pub(crate) init: &'f SpannedExpr,
  pub(crate) is_const: bool,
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

  pub(crate) fn is_abstract(&self) -> bool {
    matches!(self, ClassLike::Class(c) if c.is_abstract)
  }

  pub(crate) fn body(&self) -> &'a [SpannedItem] {
    match self {
      ClassLike::Class(c) => &c.body,
      ClassLike::Object(o) => &o.body,
    }
  }

  pub(crate) fn fields(&self) -> impl Iterator<Item = Field<'a>> {
    self.body().iter().filter_map(|member| match &member.node {
      Item::Const(c) => Some(Field {
        name: c.name.as_str(),
        init: &c.expr,
        is_const: true,
      }),
      Item::Let(l) => Some(Field {
        name: l.name.as_str(),
        init: &l.expr,
        is_const: false,
      }),
      Item::Property(p) => Some(Field {
        name: p.name.as_str(),
        init: &p.expr,
        is_const: p.readonly,
      }),
      _ => None,
    })
  }

  pub(crate) fn properties(&self) -> impl Iterator<Item = &'a ItemProperty> {
    self.body().iter().filter_map(|member| match &member.node {
      Item::Property(p) => Some(p),
      _ => None,
    })
  }

  pub(crate) fn methods(&self) -> impl Iterator<Item = (&'a ItemMethod, bool, bool, bool)> {
    self.body().iter().filter_map(|member| match &member.node {
      Item::Method(m) => Some((m, false, false, false)),
      Item::PrefixedMethod(m) => Some((
        &m.method,
        matches!(m.prefix, Prefix::Native | Prefix::OverrideNative),
        matches!(
          m.prefix,
          Prefix::Override | Prefix::OverrideFallible | Prefix::OverrideNative
        ),
        matches!(m.prefix, Prefix::Abstract),
      )),
      _ => None,
    })
  }

  pub(crate) fn validate(&self) -> Result<(), CompileError> {
    let unsupported = self.body().iter().find(|member| {
      !matches!(
        member.node,
        Item::Const(_)
          | Item::Let(_)
          | Item::Property(_)
          | Item::Method(_)
          | Item::PrefixedMethod(_)
      )
    });
    match unsupported {
      Some(other) => Err(CompileError::Unsupported(format!(
        "item inside a class/object body: {other:?}"
      ))),
      None => Ok(()),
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
pub(crate) fn collect_classes_into<'a>(
  items: &[ClassLike<'a>],
  classes: &mut HashMap<String, ClassInfo<'a>>,
) -> Result<HashMap<String, GlobalIdx>, CompileError> {
  let mut globals = HashMap::new();

  for (i, item) in items.iter().enumerate() {
    item.validate()?;

    let name = item.name();
    if classes.contains_key(name) {
      return Err(CompileError::DuplicateClass(name.to_string()));
    }

    // Collecting the parent fields before adding the current class's fields
    let mut fields = item.parent()?.map_or_default(|p| classes[p].fields.clone());

    let parent = item.parent()?;
    let init_arity = match item
      .methods()
      .find(|(m, _, _, _)| m.signature.ident == "initialize")
    {
      Some((m, _, _, _)) => Some(param_count(m)?),
      None => parent.and_then(|p| classes[p].init_arity),
    };

    // Only taking the fields, not the methods.
    for field in item.fields() {
      if fields.iter().any(|f| f.name == field.name) {
        return Err(CompileError::DuplicateField(field.name.to_owned()));
      }
      fields.push(field);
    }
    classes.insert(
      name.to_owned(),
      ClassInfo {
        id: ClassId(u32::try_from(i).unwrap()),
        fields,
        init_arity,
      },
    );
    if item.is_object() {
      let slot = GlobalIdx(u32::try_from(globals.len()).unwrap());
      globals.insert(name.to_owned(), slot);
    }
  }
  Ok(globals)
}

#[derive(Debug)]
/// What every class compiles against; only the item and its vtable change.
pub(crate) struct ClassCompiler<'a> {
  pub(crate) classes: &'a HashMap<String, ClassInfo<'a>>,
  pub(crate) globals: &'a HashMap<String, GlobalIdx>,
  pub(crate) natives: &'a NativeTable,
  pub(crate) program: &'a mut Program,
  pub(crate) variadics: &'a mut Vec<(ClassId, String, u32)>,
}

impl ClassCompiler<'_> {
  /// Compiles properties and methods on top of the given vtable.
  pub(crate) fn compile_members(
    &mut self,
    item: &ClassLike,
    mut vtable: HashMap<MethodNameIdx, MethodRef>,
  ) -> Result<HashMap<MethodNameIdx, MethodRef>, CompileError> {
    info!("compiling members of {}", item.name());

    let info = &self.classes[item.name()];

    for prop in item.properties() {
      let getter = self.program.selectors.id_of(&prop.name, 0);
      if getter.is_some_and(|id| vtable.contains_key(&id)) {
        return Err(CompileError::MustOverride(prop.name.clone()));
      }
      compile_property(prop, info, self.program, &mut vtable);
    }

    let class_abstract = item.is_abstract();

    for (method, is_native, is_overriding, is_abstract) in item.methods() {
      info!("method: {}", method.signature.ident);
      if is_abstract && !class_abstract {
        return Err(CompileError::Unsupported(
          "abstract method on non-abstract class".to_string(),
        ));
      }
      if class_abstract && !is_abstract {
        return Err(CompileError::Unsupported(
          "non-abstract method on abstract class".to_string(),
        ));
      }
      let arity = param_count(method)?;
      let exists = self
        .program
        .selectors
        .id_of(&method.signature.ident, arity)
        .is_some_and(|id| vtable.contains_key(&id));

      if !exists && is_overriding {
        return Err(CompileError::UnknownOverride(
          method.signature.ident.clone(),
        ));
      }

      if exists && !is_overriding {
        return Err(CompileError::MustOverride(method.signature.ident.clone()));
      }
      if is_native {
        link_native(
          item.name(),
          info.id,
          method,
          self.natives,
          self.program,
          &mut vtable,
          self.variadics,
        )?;
      } else {
        compile_method(
          method,
          info,
          self.classes,
          self.globals,
          self.program,
          &mut vtable,
        )?;
      }
    }

    Ok(vtable)
  }

  /// Compiles a class/object's field initializers into a zero-arg
  /// constructor method, run by `NewInstance` on the freshly allocated
  /// instance (`self` = the new object) before it's returned. `None` when
  /// there are no fields to initialize.
  pub(crate) fn compile_ctor(
    &mut self,
    item: &ClassLike,
  ) -> Result<Option<MethodRef>, CompileError> {
    let info = &self.classes[item.name()];
    let n = u32::try_from(info.fields.len()).unwrap();

    if n == 0 {
      return Ok(None);
    }

    if n > MAX_FIELDS {
      return Err(CompileError::Unsupported(format!(
        "more than {MAX_FIELDS} fields in {}",
        item.name()
      )));
    }

    let arity = u8::try_from(n + 1).unwrap();
    let mut mc = MethodCompiler::new(
      self.program,
      self.classes,
      self.globals,
      Some(info),
      None,
      u32::from(arity),
    );

    for i in 0..n {
      mc.emit(Instr::LoadLocal(SlotIdx(i + 1)));
      mc.emit(Instr::StoreField(FieldIdx(i)));
    }

    for (i, field) in info.fields.iter().enumerate() {
      let skip = mc.emit(Instr::JumpIfSet {
        bit: u8::try_from(i).unwrap(),
        target: InstrIdx(0),
      });
      mc.compile_expr(field.init)?;
      mc.emit(Instr::StoreField(FieldIdx(u32::try_from(i).unwrap())));
      mc.patch_to_here(skip);
    }
    mc.emit(Instr::PushNull);
    mc.emit(Instr::Return);
    let extra_locals = mc.next_slot - u32::from(arity);
    let code = mc.code;

    // Bracketed, arity-0 synthetic name: no user selector can ever collide
    // with it (Wollok identifiers don't contain `<`/`:`/`>`).
    let selector = self
      .program
      .selectors
      .intern(&format!("<init:{}>", item.name()), 0);
    Ok(Some(self.program.methods.define(Method::new(
      selector,
      arity,
      extra_locals,
      code,
    ))))
  }
}

pub fn compile_property(
  prop: &ItemProperty,
  info: &ClassInfo,
  program: &mut Program,
  vtable: &mut HashMap<MethodNameIdx, MethodRef>,
) {
  let getter_intern = program.selectors.intern(&prop.name, 0);
  let Some(idx) = info.fields.iter().position(|f| *f.name == prop.name) else {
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

  let mut mc = MethodCompiler::new(
    program,
    classes,
    globals,
    Some(info),
    Some(method),
    u32::from(arity),
  );
  for (i, param) in method.signature.params.iter().enumerate() {
    mc.locals
      .insert(param.name.clone(), SlotIdx(u32::try_from(i).unwrap()));
  }
  mc.compile_block(&body.stmts)?;
  mc.emit(Instr::Return);
  let extra_locals = mc.next_slot - u32::from(arity);
  let code = mc.code;

  let selector = program.selectors.intern(&method.signature.ident, arity);
  let method = Method::new(selector, arity, extra_locals, code);
  let method_ref = program.methods.define(method);
  vtable.insert(selector, method_ref);
  Ok(())
}
