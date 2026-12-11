//! `Object` methods, copied by the compiler into every class's vtable.

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub struct Object;

#[wollok::class("Object")]
impl Object {
  #[method(name = "==")]
  fn eq(this: Value, other: Value) -> bool {
    this == other
  }

  #[method(name = "className")]
  fn classname(vm: &mut Vm, program: &Program, this: Value) -> String {
    let obj = this
      .as_object()
      .expect("registered only for Value::Object receivers");
    let class_name = program.classes.name_of(vm.heap.class_of(obj));
    class_name.to_owned()
  }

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
