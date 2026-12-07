//! `Int` native methods. `Float` has none yet: same pattern, new module.

use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

pub struct Number;

#[wollok::class("Number")]
impl Number {
  fn receiver(this: Value) -> i64 {
    this
      .as_int()
      .expect("registered only for Value::Int receivers")
  }

  #[method]
  fn to_string(vm: &mut Vm, _program: &Program, this: Value) -> Value {
    let s = Self::receiver(this).to_string();
    Value::from(vm.strings.intern(&s))
  }

  /// # Panics
  /// If the argument isn't an `Int` — arithmetic/ordering across types is a
  /// real type error, unlike `==`/`!=` below, which compare cleanly instead.
  fn arg(other: Value) -> i64 {
    other
      .as_int()
      .unwrap_or_else(|| panic!("expected an Integer argument, got {other:?}"))
  }

  #[method(name = "+")]
  fn plus(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) + Self::arg(other))
  }

  #[method(name = "-")]
  fn minus(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) - Self::arg(other))
  }

  #[method(name = "*")]
  fn times(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) * Self::arg(other))
  }

  #[method(name = "/")]
  fn div(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) / Self::arg(other))
  }

  #[method(name = "%")]
  fn modulo(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) % Self::arg(other))
  }

  #[method(name = "<")]
  fn lt(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) < Self::arg(other))
  }

  #[method(name = "<=")]
  fn le(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) <= Self::arg(other))
  }

  #[method(name = ">")]
  fn gt(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) > Self::arg(other))
  }

  #[method(name = ">=")]
  fn ge(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Self::receiver(this) >= Self::arg(other))
  }

  // `==`/`!=` compare against `other.as_int()` directly (an `Option<i64>`)
  // instead of going through `arg()`: a type mismatch is just "not equal",
  // not a panic — `5 == "hola"` is `false`, it doesn't blow up.
  #[method(name = "==")]
  fn eq(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Some(Self::receiver(this)) == other.as_int())
  }

  #[method(name = "!=")]
  fn ne(_vm: &mut Vm, _program: &Program, this: Value, other: Value) -> Value {
    Value::from(Some(Self::receiver(this)) != other.as_int())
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
