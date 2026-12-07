//! Defaults every heap object falls back to when its own class has no
//! selector for it. Not real inheritance, see docs/backlog.md item 4.

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub struct Object;

#[wollok::class("Object")]
impl Object {
  #[method]
  fn to_string(vm: &mut Vm, program: &Program, this: Value) -> Value {
    let obj = this
      .as_object()
      .expect("registered only for Value::Object receivers");
    let class_name = program.classes.name_of(vm.heap.class_of(obj));
    let text = format!("a {class_name}");
    Value::from(vm.strings.intern(&text))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use hashbrown::HashMap;
  use wollok_vm::heap::ClassId;
  use wollok_vm::native::NativeTable;

  #[test]
  fn default_to_string_names_the_class() {
    let mut table = NativeTable::default();
    Object::install(&mut table);

    let mut vm = Vm::new();
    let mut program = Program::default();
    let class = program.classes.define("Bird", 0, None, HashMap::default());
    assert_eq!(class, ClassId(0));

    let obj = Value::from(vm.heap.alloc(class, vec![]));
    let f = table.lookup("Object", "toString", 0).unwrap();
    let result = f(&mut vm, &program, obj, &[]);

    let idx = result.as_str_idx().unwrap();
    assert_eq!(vm.strings.get(idx), "a Bird");
  }
}
