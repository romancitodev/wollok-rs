//! Wollok's standard library. `wollok-vm` only defines the native method
//! mechanism, the implementations live here, one module per primitive.
//! Call [`install`] once right after building a fresh `Vm`.

pub mod arrays;
pub mod booleans;
pub mod console;
pub mod numbers;
pub mod objects;
pub mod strings;
#[cfg(test)]
pub mod testing;
mod util;

pub const CORE: &str = include_str!("./core.wlk");

use wollok_vm::vm::Vm;

pub fn install(vm: &mut Vm) {
  vm.builtin_sources.push(CORE);
  numbers::Number::install(&mut vm.natives);
  booleans::Boolean::install(&mut vm.natives);
  strings::Str::install(&mut vm.natives);
  objects::Object::install(&mut vm.natives);
  arrays::Array::install(&mut vm.natives);
  console::Console::install(&mut vm.natives);
}
