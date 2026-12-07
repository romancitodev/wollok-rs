//! `Bool` native methods. `&&`/`||` are compiled as jumps, not `Send`
//! (see `wollok-compiler`), so they never reach here.

pub struct Boolean;

#[wollok::class("Boolean")]
impl Boolean {
  #[method]
  fn to_string(this: bool) -> String {
    this.to_string()
  }

  #[method]
  fn negate(this: bool) -> bool {
    !this
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use wollok_vm::native::NativeTable;
  use wollok_vm::program::Program;
  use wollok_vm::value::Value;
  use wollok_vm::vm::Vm;

  #[test]
  fn negate_flips_the_receiver() {
    let mut table = NativeTable::default();
    Boolean::install(&mut table);
    let mut vm = Vm::new();
    let program = Program::default();

    let f = table.lookup("Boolean", "negate", 0).unwrap();
    assert_eq!(
      f(&mut vm, &program, Value::from(true), &[]).as_bool(),
      Some(false)
    );
  }
}
