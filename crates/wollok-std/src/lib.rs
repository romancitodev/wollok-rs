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
  numbers::install(&mut vm.natives);
  booleans::Boolean::install(&mut vm.natives);
  strings::install(&mut vm.natives);
  objects::install(&mut vm.natives);
  arrays::install(vm);
  console::Console::install(&mut vm.natives);
}
