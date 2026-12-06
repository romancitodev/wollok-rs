//! `console`, a builtin singleton declared in `core.wlk`,
//! with `println` as a native method resolved by class name (no `ClassId`
//! juggling, see `wollok_vm::native`).

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub fn install(vm: &mut Vm) {
  vm.natives
    .register_variadic_for_class("console", "println", println);
}

fn println(vm: &mut Vm, program: &Program, _this: Value, args: &[Value]) -> Value {
  let mut text = String::new();
  for &arg in args {
    text.push_str(&crate::util::stringify(vm, program, arg));
  }
  println!("{text}");
  Value::Null
}
