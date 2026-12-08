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
