//! `Int` native methods. `Float` has none yet: same pattern, new module.

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub struct Number;

#[wollok::class("Number")]
impl Number {
  #[method]
  fn to_string(_vm: &mut Vm, _program: &Program, this: i64) -> String {
    this.to_string()
  }

  #[method(name = "+")]
  fn plus(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> i64 {
    this + other
  }

  #[method(name = "-")]
  fn minus(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> i64 {
    this - other
  }

  #[method(name = "*")]
  fn times(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> i64 {
    this * other
  }

  #[method(name = "/")]
  fn div(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> i64 {
    this / other
  }

  #[method(name = "%")]
  fn modulo(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> i64 {
    this % other
  }

  #[method(name = "<")]
  fn lt(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> bool {
    this < other
  }

  #[method(name = "<=")]
  fn le(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> bool {
    this <= other
  }

  #[method(name = ">")]
  fn gt(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> bool {
    this > other
  }

  #[method(name = ">=")]
  fn ge(_vm: &mut Vm, _program: &Program, this: i64, other: i64) -> bool {
    this >= other
  }

  // `other` stays a `Value`: `5 == "hola"` is `false`, not a type error.
  #[method(name = "==")]
  fn eq(_vm: &mut Vm, _program: &Program, this: i64, other: Value) -> bool {
    Some(this) == other.as_int()
  }

  #[method(name = "!=")]
  fn ne(_vm: &mut Vm, _program: &Program, this: i64, other: Value) -> bool {
    Some(this) != other.as_int()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use wollok_vm::native::NativeTable;

  fn table() -> NativeTable {
    let mut table = NativeTable::default();
    Number::install(&mut table);
    table
  }

  #[test]
  fn arithmetic() {
    let table = table();
    let mut vm = Vm::new();
    let program = Program::default();
    let mut call = |name, a: i64, b: i64| {
      let f = table.lookup("Number", name, 1).unwrap();
      f(&mut vm, &program, Value::from(a), &[Value::from(b)])
    };

    assert_eq!(call("+", 2, 3).as_int(), Some(5));
    assert_eq!(call("-", 5, 3).as_int(), Some(2));
    assert_eq!(call("*", 4, 3).as_int(), Some(12));
    assert_eq!(call("/", 7, 2).as_int(), Some(3));
    assert_eq!(call("%", 7, 2).as_int(), Some(1));
  }

  #[test]
  fn comparisons() {
    let table = table();
    let mut vm = Vm::new();
    let program = Program::default();
    let f = table.lookup("Number", "<", 1).unwrap();
    assert_eq!(
      f(&mut vm, &program, Value::from(2i64), &[Value::from(3i64)]).as_bool(),
      Some(true)
    );
  }

  #[test]
  fn equality_across_types_is_false_not_a_panic() {
    let table = table();
    let mut vm = Vm::new();
    let program = Program::default();
    let f = table.lookup("Number", "==", 1).unwrap();
    assert_eq!(
      f(&mut vm, &program, Value::from(5i64), &[Value::from(true)]).as_bool(),
      Some(false)
    );
  }
}
