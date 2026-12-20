//! Native method mechanism. The compiler links each `native method` into
//! its class's vtable, looked up here by class name. No implementations
//! here, those live in `wollok-std`, registered into a `Vm` via
//! `wollok_std::install`.

use crate::program::Program;
use crate::value::Value;
use crate::vm::Vm;

/// A native method implementation: receiver by value, evaluated args,
/// plus `&Program` (needed for the default `toString` and for `Vm::send`).
pub type NativeFn = fn(&mut Vm, &Program, Value, &[Value]) -> Value;

/// A native parameter type.
pub trait FromValue {
  /// # Panics
  /// If `value` is of another kind.
  fn from_value(value: Value) -> Self;
}

/// A native return type.
pub trait IntoValue {
  fn into_value(self, vm: &mut Vm) -> Value;
}

impl FromValue for Value {
  fn from_value(value: Value) -> Self {
    value
  }
}

impl FromValue for i64 {
  fn from_value(value: Value) -> Self {
    value
      .as_int()
      .unwrap_or_else(|| panic!("expected an Integer, got {value:?}"))
  }
}

impl FromValue for bool {
  fn from_value(value: Value) -> Self {
    value
      .as_bool()
      .unwrap_or_else(|| panic!("expected a Boolean, got {value:?}"))
  }
}

impl IntoValue for Value {
  fn into_value(self, _vm: &mut Vm) -> Value {
    self
  }
}

impl IntoValue for i64 {
  fn into_value(self, _vm: &mut Vm) -> Value {
    Value::from(self)
  }
}

impl IntoValue for bool {
  fn into_value(self, _vm: &mut Vm) -> Value {
    Value::from(self)
  }
}

impl IntoValue for String {
  fn into_value(self, vm: &mut Vm) -> Value {
    Value::from(vm.strings.intern(&self))
  }
}

impl IntoValue for () {
  fn into_value(self, _vm: &mut Vm) -> Value {
    Value::Null
  }
}

/// How many arguments a registered native method accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Arity {
  Exact(u8),
  /// Matches any argument count (e.g. `console.println`).
  Any,
}

impl Arity {
  fn matches(self, arity: u8) -> bool {
    match self {
      Arity::Exact(a) => a == arity,
      Arity::Any => true,
    }
  }
}

#[derive(Debug)]
struct Entry {
  class: &'static str,
  name: &'static str,
  arity: Arity,
  method: NativeFn,
}

/// Every native method, keyed by `(key, selector, arity)`.
///
/// ponytail: linear scan per lookup, fine at stdlib scale. Switch to a
/// nested `HashMap` if this ever grows into the hundreds.
#[derive(Debug, Default)]
pub struct NativeTable {
  entries: Vec<Entry>,
}

impl NativeTable {
  /// Registers a native method for the given `class`, `selector`, and `arity`.
  pub fn register(&mut self, class: &'static str, name: &'static str, arity: u8, method: NativeFn) {
    self.entries.push(Entry {
      class,
      name,
      arity: Arity::Exact(arity),
      method,
    });
  }

  /// Registers a variadic native method for the given `class` and `selector`
  ///
  /// It's obvious that the Arity is [`Arity::Any`] for variadic methods.
  pub fn register_variadic(&mut self, class: &'static str, name: &'static str, method: NativeFn) {
    self.entries.push(Entry {
      class,
      name,
      arity: Arity::Any,
      method,
    });
  }

  /// Position of a native method, for `MethodRef::Native`.
  ///
  /// # Panics
  /// If the table holds more than `u32::MAX` methods.
  #[must_use]
  pub fn find(&self, class: &str, selector: &str, arity: u8) -> Option<u32> {
    self
      .entries
      .iter()
      .position(|e| e.class == class && e.name == selector && e.arity.matches(arity))
      .map(|idx| u32::try_from(idx).expect("more than u32::MAX natives"))
  }

  /// # Panics
  /// If `idx` did not come from [`Self::find`].
  #[must_use]
  pub fn get(&self, idx: u32) -> NativeFn {
    self.entries[idx as usize].method
  }

  pub(crate) fn name(&self, idx: u32) -> (&'static str, &'static str) {
    let entry = &self.entries[idx as usize];
    (entry.class, entry.name)
  }

  #[must_use]
  pub fn is_variadic(&self, idx: u32) -> bool {
    self.entries[idx as usize].arity == Arity::Any
  }

  #[must_use]
  pub fn lookup(&self, class: &str, selector: &str, arity: u8) -> Option<NativeFn> {
    self.find(class, selector, arity).map(|idx| self.get(idx))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn always_42(_vm: &mut Vm, _program: &Program, _receiver: Value, _args: &[Value]) -> Value {
    Value::from(42i64)
  }

  #[test]
  fn natives_are_keyed_by_class_name_and_arity() {
    let mut table = NativeTable::default();
    table.register("Number", "answer", 0, always_42);

    assert!(table.lookup("Number", "answer", 0).is_some());
    assert!(table.lookup("Number", "answer", 1).is_none());
    assert!(table.lookup("Boolean", "answer", 0).is_none());
  }

  #[test]
  fn variadic_class_keyed_methods_match_any_arity() {
    let mut table = NativeTable::default();
    table.register_variadic("console", "println", always_42);

    assert!(table.lookup("console", "println", 0).is_some());
    assert!(table.lookup("console", "println", 1).is_some());
    assert!(table.lookup("console", "println", 5).is_some());
  }
}
