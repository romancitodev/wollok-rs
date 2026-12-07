use wollok_vm::{program::Program, value::Value, vm::Vm};

pub struct Array;

#[wollok::class("Array")]
impl Array {
  #[method]
  fn add(vm: &mut Vm, _program: &Program, this: Value, element: Value) -> Value {
    let obj = this.as_object().expect("Array receiver");
    vm.heap.push_field(obj, element);
    Value::Null
  }

  #[method]
  fn to_string(vm: &mut Vm, program: &Program, this: Value) -> Value {
    let obj = this.as_object().expect("Array receiver");
    let elements = vm.heap.fields(obj).to_vec(); // Value es Copy, clonar el slice es barato
    let parts: Vec<String> = elements
      .into_iter()
      .map(|el| crate::util::stringify(vm, program, el))
      .collect();
    let text = format!("[{}]", parts.join(", "));
    Value::from(vm.strings.intern(&text))
  }
}
