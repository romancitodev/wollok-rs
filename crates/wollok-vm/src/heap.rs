use crate::bytecode::ClosureIdx;
use crate::value::Value;

/// Index into the heap arena, not a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjRef(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClosureRef(u32);

#[derive(Debug, Clone, Copy)]
pub(crate) struct CellRef(usize);

#[derive(Debug, Clone)]
pub struct ClosureInstance {
  pub(crate) captures: Vec<CellRef>,
  pub definition: ClosureIdx,
  pub receiver: Value,
}

impl core::fmt::Display for ObjRef {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(f, "<object {}>", self.0)
  }
}

pub mod classes {
  use super::ClassId;

  pub const OBJECT: ClassId = ClassId(0);
  pub const NUMBER: ClassId = ClassId(1);
  pub const BOOLEAN: ClassId = ClassId(2);
  pub const STRING: ClassId = ClassId(3);
  pub const ARRAY: ClassId = ClassId(4);
  pub const CLOSURE: ClassId = ClassId(5);

  pub const ALL: [(ClassId, &str); 6] = [
    (OBJECT, "Object"),
    (NUMBER, "Number"),
    (BOOLEAN, "Boolean"),
    (STRING, "String"),
    (ARRAY, "Array"),
    (CLOSURE, "Closure"),
  ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClassId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FieldIdx(pub u32);

#[derive(Debug, Clone)]
pub struct HeapObject {
  pub class: ClassId,
  pub fields: Vec<Value>,
}

#[derive(Debug, Default)]
pub struct Heap {
  objects: Vec<HeapObject>,
  closures: Vec<ClosureInstance>,
  cells: Vec<Value>,
}

impl Heap {
  #[must_use]
  pub fn new() -> Self {
    Self::default()
  }

  /// # Panics
  /// Panics if the next closure index exceeds `u32::MAX`.
  pub fn alloc_closure(&mut self, definition: ClosureIdx, receiver: Value) -> ClosureRef {
    self.alloc_capturing_closure(definition, receiver, Vec::new())
  }

  pub(crate) fn alloc_cell(&mut self, value: Value) -> CellRef {
    let cell = CellRef(self.cells.len());
    self.cells.push(value);
    cell
  }

  pub(crate) fn cell(&self, cell: CellRef) -> Value {
    self.cells[cell.0]
  }

  pub(crate) fn set_cell(&mut self, cell: CellRef, value: Value) {
    self.cells[cell.0] = value;
  }

  pub(crate) fn alloc_capturing_closure(
    &mut self,
    definition: ClosureIdx,
    receiver: Value,
    captures: Vec<CellRef>,
  ) -> ClosureRef {
    let idx = u32::try_from(self.closures.len()).expect("heap grew past u32::MAX closures");
    self.closures.push(ClosureInstance {
      captures,
      definition,
      receiver,
    });
    ClosureRef(idx)
  }

  #[must_use]
  pub fn closure(&self, reference: ClosureRef) -> &ClosureInstance {
    &self.closures[reference.0 as usize]
  }

  pub fn push_field(&mut self, obj: ObjRef, value: Value) {
    self.write_barrier(obj, value);
    self.objects[obj.0 as usize].fields.push(value);
  }

  #[must_use]
  pub fn fields(&self, obj: ObjRef) -> &[Value] {
    &self.objects[obj.0 as usize].fields
  }

  /// # Panics
  /// Panics if the heap ever grows past `u32::MAX` live objects.
  pub fn alloc(&mut self, class: ClassId, fields: Vec<Value>) -> ObjRef {
    let idx = self.objects.len();
    self.objects.push(HeapObject { class, fields });
    ObjRef(u32::try_from(idx).expect("heap grew past u32::MAX objects"))
  }

  #[must_use]
  pub fn class_of(&self, obj: ObjRef) -> ClassId {
    self.objects[obj.0 as usize].class
  }

  #[must_use]
  pub fn read_field(&self, obj: ObjRef, field: FieldIdx) -> Value {
    self.objects[obj.0 as usize].fields[field.0 as usize]
  }

  /// Only way to mutate a field — routes through the write barrier hook.
  pub fn write_field(&mut self, obj: ObjRef, field: FieldIdx, value: Value) {
    self.write_barrier(obj, value);
    self.objects[obj.0 as usize].fields[field.0 as usize] = value;
  }

  #[allow(clippy::unused_self)]
  fn write_barrier(&mut self, _obj: ObjRef, _value: Value) {
    // no-op until there's a generational GC
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn closures_with_the_same_definition_keep_their_own_receivers() {
    let mut heap = Heap::new();
    let definition = ClosureIdx(7);
    let first = heap.alloc_closure(definition, Value::Int(1));
    let second = heap.alloc_closure(definition, Value::Int(2));

    assert_ne!(first, second);
    assert_eq!(heap.closure(first).definition, definition);
    assert_eq!(heap.closure(second).definition, definition);
    assert_eq!(heap.closure(first).receiver, Value::Int(1));
    assert_eq!(heap.closure(second).receiver, Value::Int(2));
  }

  #[test]
  fn alloc_read_write_roundtrip() {
    let mut heap = Heap::new();
    let obj = heap.alloc(ClassId(1), vec![Value::from(1i64), Value::from(2i64)]);

    assert_eq!(heap.class_of(obj), ClassId(1));
    assert_eq!(heap.read_field(obj, FieldIdx(0)).as_int(), Some(1));

    heap.write_field(obj, FieldIdx(0), Value::from(99i64));
    assert_eq!(heap.read_field(obj, FieldIdx(0)).as_int(), Some(99));
    assert_eq!(heap.read_field(obj, FieldIdx(1)).as_int(), Some(2));
  }

  #[test]
  fn writing_one_object_never_touches_another_objects_fields() {
    let mut heap = Heap::new();
    let a = heap.alloc(ClassId(1), vec![Value::from(1i64)]);
    let b = heap.alloc(ClassId(1), vec![Value::from(2i64)]);

    heap.write_field(a, FieldIdx(0), Value::from(-1i64));

    assert_eq!(heap.read_field(a, FieldIdx(0)).as_int(), Some(-1));
    assert_eq!(
      heap.read_field(b, FieldIdx(0)).as_int(),
      Some(2),
      "writing object a must not leak into object b"
    );
  }
}
