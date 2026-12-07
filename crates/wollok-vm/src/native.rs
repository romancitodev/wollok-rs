//! Native method mechanism: `Int`/`Float`/`Bool`/`Str` primitives, plus
//! two fallback buckets for `Value::Object` (generic `toString`-style
//! defaults, and per-class-name natives like `console`). No
//! implementations here, those live in `wollok-std`, registered into a
//! `Vm` via `wollok_std::install`. Not real inheritance, see
//! `docs/backlog.md` item 4.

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

  #[must_use]
  pub fn is_variadic(&self, idx: u32) -> bool {
    self.entries[idx as usize].arity == Arity::Any
  }

  #[must_use]
  pub fn lookup(&self, class: &str, selector: &str, arity: u8) -> Option<NativeFn> {
    self.find(class, selector, arity).map(|idx| self.get(idx))
  }
}

/// Looks up and calls a native method on `receiver`. Only for true
/// primitives, an `Object` receiver never reaches this.
///
/// # Panics
/// If `receiver`'s kind has no method registered for `selector`/this arity.
pub fn dispatch(
  vm: &mut Vm,
  program: &Program,
  selector: &str,
  receiver: Value,
  args: &[Value],
) -> Value {
  let arity = u8::try_from(args.len()).expect("more than 255 args");
  let class = class_name_of(&receiver);
  match vm.natives.lookup(class, selector, arity) {
    Some(method) => method(vm, program, receiver, args),
    None => panic!(
      "{} does not understand #{}",
      class_name_of(&receiver),
      selector
    ),
  }
}

/// Human-readable receiver name for "X does not understand #y" panics.
/// Covers `Null`/`Object` too, unlike `PrimitiveKind`.
#[must_use]
pub fn class_name_of(value: &Value) -> &'static str {
  match value {
    Value::Null => "Null",
    Value::Bool(_) => "Boolean",
    Value::Int(_) => "Number",
    Value::Float(_) => "Float",
    Value::Str(_) => "String",
    Value::Object(_) => "Object",
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn always_42(_vm: &mut Vm, _program: &Program, _receiver: Value, _args: &[Value]) -> Value {
    Value::from(42i64)
  }

  #[test]
  fn a_registered_method_is_found_by_kind_name_and_arity() {
    let mut table = NativeTable::default();
    table.register("Number", "answer", 0, always_42);

    assert!(table.lookup("Number", "answer", 0).is_some());
  }

  #[test]
  fn wrong_arity_or_wrong_kind_misses() {
    let mut table = NativeTable::default();
    table.register("Number", "answer", 0, always_42);

    assert!(table.lookup("Number", "answer", 1).is_none());
    assert!(table.lookup("Boolean", "answer", 0).is_none());
  }

  #[test]
  fn object_is_a_separate_bucket_from_every_primitive() {
    let mut table = NativeTable::default();
    table.register("Object", "toString", 0, always_42);

    assert!(table.lookup("Object", "toString", 0).is_some());
    assert!(table.lookup("Number", "toString", 0).is_none());
  }

  #[test]
  fn class_keyed_methods_are_pinned_to_that_exact_class_name() {
    let mut table = NativeTable::default();
    table.register("console", "println", 1, always_42);

    assert!(table.lookup("console", "println", 1).is_some());
    assert!(
      table.lookup("Bird", "println", 1).is_none(),
      "a different class must not see console's native method"
    );
    assert!(
      table.lookup("Object", "println", 1).is_none(),
      "a class-keyed method must not leak into the generic Object bucket"
    );
  }

  #[test]
  fn variadic_class_keyed_methods_match_any_arity() {
    let mut table = NativeTable::default();
    table.register_variadic("console", "println", always_42);

    assert!(table.lookup("console", "println", 0).is_some());
    assert!(table.lookup("console", "println", 1).is_some());
    assert!(table.lookup("console", "println", 5).is_some());
  }

  #[test]
  fn dispatch_calls_the_registered_method() {
    let mut vm = Vm::new();
    let program = Program::default();
    vm.natives.register("Number", "answer", 0, always_42);

    assert_eq!(
      dispatch(&mut vm, &program, "answer", Value::from(1i64), &[]).as_int(),
      Some(42)
    );
  }

  #[test]
  #[should_panic(expected = "Number does not understand #nope")]
  fn dispatch_panics_with_a_clear_message_when_nothing_matches() {
    let mut vm = Vm::new();
    let program = Program::default();
    dispatch(&mut vm, &program, "nope", Value::from(1i64), &[]);
  }

  #[test]
  fn receiver_kind_names_match_wollok_class_names() {
    assert_eq!(class_name_of(&Value::from(1i64)), "Number");
    assert_eq!(class_name_of(&Value::from(1.0f64)), "Float");
    assert_eq!(class_name_of(&Value::from(true)), "Boolean");
    assert_eq!(class_name_of(&Value::Null), "Null");
  }

  #[test]
  fn values_convert_both_ways() {
    let mut vm = Vm::new();
    assert_eq!(i64::from_value(7i64.into_value(&mut vm)), 7);
    assert!(bool::from_value(true.into_value(&mut vm)));
    assert!(().into_value(&mut vm).is_null());
    let text = String::from("hola").into_value(&mut vm);
    assert_eq!(vm.strings.get(text.as_str_idx().unwrap()), "hola");
  }
}
