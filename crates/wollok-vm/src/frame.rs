use crate::bytecode::SlotIdx;
use crate::heap::{CellRef, ClosureRef};
use crate::value::Value;
use std::collections::HashMap;

/// One method activation.
pub struct Frame {
  pub(crate) closure: Option<ClosureRef>,
  pub(crate) captured_locals: HashMap<SlotIdx, CellRef>,
  pub receiver: Value,
  pub locals: Vec<Value>,
  pub stack: Vec<Value>,
  pub ip: usize,
}

impl Frame {
  #[must_use]
  pub fn new(receiver: Value, locals: Vec<Value>) -> Self {
    Self {
      closure: None,
      captured_locals: HashMap::new(),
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
