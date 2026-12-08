use crate::bytecode::{Instr, MethodNameIdx};
use crate::dispatch::MethodRef;

#[derive(Debug, Clone)]
pub struct Method {
  pub selector: MethodNameIdx,
  pub arity: u8,
  /// Locals beyond the params (which occupy slots `0..arity`).
  pub extra_locals: u32,
  pub code: Vec<Instr>,
}

impl Method {
  #[must_use]
  pub fn new(selector: MethodNameIdx, arity: u8, extra_locals: u32, code: Vec<Instr>) -> Self {
    Self {
      selector,
      arity,
      extra_locals,
      code,
    }
  }
}

/// Compiled method bodies, indexed by `MethodRef`.
#[derive(Debug, Default)]
pub struct MethodTable {
  methods: Vec<Method>,
}

impl MethodTable {
  /// # Panics
  /// Panics if more than `u32::MAX` methods get compiled.
  pub fn define(&mut self, method: Method) -> MethodRef {
    let idx = self.methods.len();
    self.methods.push(method);
    MethodRef::Bytecode(u32::try_from(idx).expect("more than u32::MAX methods"))
  }

  #[must_use]
  pub fn get(&self, method_ref: MethodRef) -> &Method {
    match method_ref {
      MethodRef::Bytecode(idx) => &self.methods[idx as usize],
      MethodRef::Native(_) => unreachable!(),
    }
  }
}
