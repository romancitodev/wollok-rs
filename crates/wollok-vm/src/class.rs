// use std::collections::HashMap;

use hashbrown::HashMap;

use crate::bytecode::{MethodNameIdx, MethodSlot};
use crate::dispatch::MethodRef;
use crate::heap::ClassId;

#[derive(Debug, Clone)]
pub struct ClassDef {
  pub name: String,
  pub field_count: u32,
  /// Runs field initializers on a freshly allocated instance. `None`
  /// when the class has no fields to initialize.
  ctor: Option<MethodRef>,
  vtable: VTable,
  superclass: Option<ClassId>,
}

#[derive(Debug, Clone)]
pub struct VTable {
  slots: HashMap<MethodNameIdx, MethodSlot>,
  entries: Vec<MethodRef>,
}

#[derive(Debug, Default)]
pub struct ClassTable {
  classes: Vec<ClassDef>,
}

impl ClassTable {
  /// # Panics
  /// Panics if more than `u32::MAX` classes get defined.
  pub fn define(
    &mut self,
    name: impl Into<String>,
    field_count: u32,
    ctor: Option<MethodRef>,
    methods: HashMap<MethodNameIdx, MethodRef>,
    superclass: Option<ClassId>,
  ) -> ClassId {
    let idx = self.classes.len();

    let mut slots = HashMap::with_capacity(methods.len());
    let mut entries = Vec::with_capacity(methods.len());

    for (slot, (selector, method)) in methods.into_iter().enumerate() {
      let slot = MethodSlot(u32::try_from(slot).expect("more than u32::MAX methods in a class"));

      slots.insert(selector, slot);
      entries.push(method);
    }

    let vtable = VTable { slots, entries };

    self.classes.push(ClassDef {
      name: name.into(),
      field_count,
      ctor,
      vtable,
      superclass,
    });
    ClassId(u32::try_from(idx).expect("more than u32::MAX classes"))
  }

  /// Inserts a method into the class's vtable, or updates an existing slot.
  ///
  /// # Panics
  ///
  /// Panics if the number of entries exceeds `u32::MAX`.
  pub fn insert(&mut self, class: ClassId, selector: MethodNameIdx, method: MethodRef) {
    let vtable = &mut self.classes[class.0 as usize].vtable;
    if let Some(slot) = vtable.slots.get_mut(&selector) {
      vtable.entries[slot.0 as usize] = method;
    } else {
      let slot = MethodSlot(
        u32::try_from(vtable.entries.len()).expect("more than u32::MAX methods in a class"),
      );
      vtable.slots.insert(selector, slot);
      vtable.entries.push(method);
    }
  }

  #[must_use]
  pub fn ctor(&self, ClassId(id): ClassId) -> Option<MethodRef> {
    self.classes[id as usize].ctor
  }

  #[must_use]
  pub fn lookup(&self, ClassId(id): ClassId, selector: MethodNameIdx) -> Option<MethodRef> {
    let vtable = &self.classes[id as usize].vtable;

    let slot = vtable.slots.get(&selector)?;
    vtable.entries.get(slot.0 as usize).copied()
  }

  #[must_use]
  pub fn field_count(&self, ClassId(id): ClassId) -> u32 {
    self.classes[id as usize].field_count
  }

  #[must_use]
  pub fn name_of(&self, ClassId(id): ClassId) -> &str {
    &self.classes[id as usize].name
  }

  pub(crate) fn method_owner(
    &self,
    mut class: ClassId,
    selector: MethodNameIdx,
    method: MethodRef,
  ) -> &str {
    let mut owner = class;
    loop {
      if self.lookup(class, selector) == Some(method) || self.ctor(class) == Some(method) {
        owner = class;
      }
      let Some(parent) = self.superclass(class) else {
        break;
      };
      class = parent;
    }
    self.name_of(owner)
  }

  #[must_use]
  pub fn superclass(&self, ClassId(id): ClassId) -> Option<ClassId> {
    self.classes[id as usize].superclass
  }
}
