#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
  /// An AST shape the VM has no bytecode/value representation for yet.
  Unsupported(String),
  UndefinedName(String),
  DuplicateClass(String),
  MissingNative(String),
  AssignToConst(String),
}

impl std::fmt::Display for CompileError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      CompileError::Unsupported(what) => write!(f, "not supported yet: {what}"),
      CompileError::UndefinedName(name) => write!(f, "undefined name: {name}"),
      CompileError::DuplicateClass(name) => write!(f, "duplicate class: {name}"),
      CompileError::MissingNative(name) => write!(f, "missing native: {name}"),
      CompileError::AssignToConst(name) => write!(f, "assign to const: {name}"),
    }
  }
}

impl std::error::Error for CompileError {}
