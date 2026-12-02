use wollok_vm::{program::Program, value::Value, vm::Vm};

pub fn install(vm: &mut Vm) {
  vm.builtin_classes.push("Array");
  vm.builtin_classes.push("Set");
  vm.natives.register_for_class("Array", "add", 1, add);
  vm.natives
    .register_for_class("Array", "toString", 0, to_string);
  // vm.natives.register_for_class("Array", "size", 0, size);
  // vm.natives.register_for_class("Array", "get", 1, get);
}

fn add(vm: &mut Vm, _program: &Program, this: Value, args: &[Value]) -> Value {
  let obj = this.as_object().expect("Array receiver");
  vm.heap.push_field(obj, args[0]); // método nuevo en Heap, ver abajo
  Value::Null
}

fn to_string(vm: &mut Vm, program: &Program, this: Value, _args: &[Value]) -> Value {
  let obj = this.as_object().expect("Array receiver");
  let elements = vm.heap.fields(obj).to_vec(); // Value es Copy, clonar el slice es barato
  let parts: Vec<String> = elements
    .into_iter()
    .map(|el| crate::util::stringify(vm, program, el))
    .collect();
  let text = format!("[{}]", parts.join(", "));
  Value::from(vm.strings.intern(&text))
}
