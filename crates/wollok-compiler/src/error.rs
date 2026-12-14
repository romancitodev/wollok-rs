#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
  /// An AST shape the VM has no bytecode/value representation for yet.
  Unsupported(String),
  UndefinedName(String),
  DuplicateField(String),
  DuplicateClass(String),
  MissingNative(String),
  AssignToConst(String),
  MustOverride(String),
  UnknownOverride(String),
  /// A singleton `object` whose `initialize` takes parameters.
  ObjectInitializeParams(String),
  InitializeArity {
    class: String,
    expected: u8,
    got: usize,
  },
  UnknownField {
    class: String,
    field: String,
  },
  MixedArgs(String),
}

impl std::fmt::Display for CompileError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      CompileError::Unsupported(what) => write!(f, "not supported yet: {what}"),
      CompileError::UndefinedName(name) => write!(f, "undefined name: {name}"),
      CompileError::DuplicateField(name) => write!(f, "duplicate field: {name}"),
      CompileError::DuplicateClass(name) => write!(f, "duplicate class: {name}"),
      CompileError::MissingNative(name) => write!(f, "missing native: {name}"),
      CompileError::AssignToConst(name) => write!(f, "assign to const: {name}"),
      CompileError::MustOverride(name) => write!(f, "must override: {name}"),
      CompileError::UnknownOverride(name) => write!(f, "unknown override: {name}"),
      CompileError::ObjectInitializeParams(name) => {
        write!(f, "object {name}: initialize can't take parameters")
      }
      CompileError::InitializeArity {
        class,
        expected,
        got,
      } => {
        write!(
          f,
          "initialize arity mismatch: class {class}, expected {expected}, got {got}"
        )
      }
      CompileError::UnknownField { class, field } => {
        write!(f, "unknown field: {field} in class {class}")
      }
      CompileError::MixedArgs(name) => write!(
        f,
        "mixed args in {name}, only fully positional args or named, but not both."
      ),
    }
  }
}

impl std::error::Error for CompileError {}

#[cfg(test)]
mod tests {
  use super::CompileError::*;

  #[test]
  fn every_error_has_its_own_message() {
    let s = |x: &str| x.to_string();
    for (err, text) in [
      (Unsupported(s("x")), "not supported yet: x"),
      (UndefinedName(s("x")), "undefined name: x"),
      (DuplicateField(s("x")), "duplicate field: x"),
      (DuplicateClass(s("x")), "duplicate class: x"),
      (MissingNative(s("x")), "missing native: x"),
      (AssignToConst(s("x")), "assign to const: x"),
      (MustOverride(s("x")), "must override: x"),
      (UnknownOverride(s("x")), "unknown override: x"),
      (
        UnknownField {
          class: s("A"),
          field: s("x"),
        },
        "unknown field: x in class A",
      ),
      (
        MixedArgs(s("A")),
        "mixed args in A, only fully positional args or named, but not both.",
      ),
      (
        ObjectInitializeParams(s("o")),
        "object o: initialize can't take parameters",
      ),
      (
        InitializeArity {
          class: s("A"),
          expected: 1,
          got: 2,
        },
        "initialize arity mismatch: class A, expected 1, got 2",
      ),
    ] {
      assert_eq!(err.to_string(), text);
    }
  }
}
