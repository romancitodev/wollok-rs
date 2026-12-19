use crate::bytecode::StrIdx;
use crate::heap::{ClosureRef, ObjRef};

/// Only touch via the accessors below, not a direct match, outside this module.
///
/// `Str` holds an index into `Vm::strings`, not the bytes themselves —
/// keeps `Value` cheap and `Copy` (see the arena-heap rationale in
/// `docs/vm-design.md`) instead of an `Rc<str>` that would need refcounting
/// on every copy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
  Null,
  Bool(bool),
  Int(i64),
  Float(f64),
  Object(ObjRef),
  Str(StrIdx),
  Closure(ClosureRef),
}

impl core::fmt::Display for Value {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    match self {
      Value::Null => write!(f, "null"),
      Value::Bool(b) => write!(f, "{b}"),
      Value::Int(n) => write!(f, "{n}"),
      Value::Float(n) => write!(f, "{n}"),
      Value::Object(r) => write!(f, "<object {r}>"),
      Value::Str(idx) => write!(f, "<str {idx:?}>"),
      Value::Closure(r) => write!(f, "<closure {r:?}>"),
    }
  }
}

impl Value {
  #[must_use]
  pub fn is_null(&self) -> bool {
    matches!(self, Value::Null)
  }

  #[must_use]
  pub fn as_bool(&self) -> Option<bool> {
    match self {
      Value::Bool(b) => Some(*b),
      _ => None,
    }
  }

  #[must_use]
  pub fn as_int(&self) -> Option<i64> {
    match self {
      Value::Int(n) => Some(*n),
      _ => None,
    }
  }

  #[must_use]
  pub fn as_float(&self) -> Option<f64> {
    match self {
      Value::Float(n) => Some(*n),
      _ => None,
    }
  }

  #[must_use]
  pub fn as_object(&self) -> Option<ObjRef> {
    match self {
      Value::Object(r) => Some(*r),
      _ => None,
    }
  }

  #[must_use]
  pub fn as_str_idx(&self) -> Option<StrIdx> {
    match self {
      Value::Str(idx) => Some(*idx),
      _ => None,
    }
  }
}

impl From<bool> for Value {
  fn from(b: bool) -> Self {
    Value::Bool(b)
  }
}

impl From<i64> for Value {
  fn from(n: i64) -> Self {
    Value::Int(n)
  }
}

impl From<f64> for Value {
  fn from(n: f64) -> Self {
    Value::Float(n)
  }
}

impl From<ObjRef> for Value {
  fn from(r: ObjRef) -> Self {
    Value::Object(r)
  }
}

impl From<StrIdx> for Value {
  fn from(idx: StrIdx) -> Self {
    Value::Str(idx)
  }
}
