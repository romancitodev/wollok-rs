//! `Str` native methods. Same pattern as `numbers`/`booleans`. Stringify a
//! non-`Str` argument with `crate::util::stringify`.

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub struct Str;

#[wollok::class("String")]
impl Str {
  fn to_string(vm: &Vm, this: Value) -> String {
    let idx = this
      .as_str_idx()
      .expect("registered only for Value::Str receivers");
    vm.strings.get(idx).to_owned()
  }

  #[method(name = "+")]
  fn concat(vm: &mut Vm, program: &Program, this: Value, rhs: Value) -> Value {
    let lhs = Self::to_string(vm, this);
    let rhs = crate::util::stringify(vm, program, rhs);
    let combined = format!("{lhs}{rhs}");
    Value::from(vm.strings.intern(&combined))
  }
}
