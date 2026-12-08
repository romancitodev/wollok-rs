use crate::value::Value;

/// One method activation.
pub struct Frame {
  pub receiver: Value,
  pub locals: Vec<Value>,
  pub stack: Vec<Value>,
  pub ip: usize,
}

impl Frame {
  #[must_use]
  pub fn new(receiver: Value, locals: Vec<Value>) -> Self {
    Self {
      receiver,
      locals,
      stack: Vec::new(),
      ip: 0,
    }
  }

  pub fn push(&mut self, value: Value) {
    self.stack.push(value);
  }

  /// # Panics
  /// On stack underflow.
  pub fn pop(&mut self) -> Value {
    self.stack.pop().expect("operand stack underflow")
  }
}
