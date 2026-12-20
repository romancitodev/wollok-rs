use crate::bytecode::{CaptureSource, Instr};
pub use crate::class::ClassTable;
use crate::method::MethodTable;
use crate::selector::SelectorTable;
use crate::strings::StringTable;
use crate::value::Value;

#[derive(Debug)]
pub struct ClosureDef {
  pub arity: u8,
  pub extra_locals: u32,
  pub externals: Vec<CaptureSource>,
  pub code: Vec<Instr>,
}

/// Fixed once compiled. `Vm` holds what changes at runtime (heap, caches,
/// and — since native methods like `toString` can produce a brand new
/// string — `strings` too; see `crate::strings::StringTable`).
#[derive(Debug, Default)]
pub struct Program {
  pub closures: Vec<ClosureDef>,
  pub methods: MethodTable,
  pub classes: ClassTable,
  pub selectors: SelectorTable,
  pub consts: Vec<Value>,
  pub globals: u32,
  pub cache_slots: u32,
  pub strings: StringTable,
}
