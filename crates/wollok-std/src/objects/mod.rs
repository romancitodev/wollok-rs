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
