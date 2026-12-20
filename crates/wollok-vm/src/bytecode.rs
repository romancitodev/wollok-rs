use crate::dispatch::CacheSlotIdx;
use crate::heap::{ClassId, FieldIdx};

#[derive(Debug, Clone, PartialEq)]
pub enum CaptureSource {
  ParentLocal(SlotIdx), // the capture is from a local variable in the parent closure
  ParentCapture(CaptureIdx), // in case the capture is from a parent closure
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CaptureIdx(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConstIdx(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotIdx(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodNameIdx(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodSlot(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClosureIdx(pub u32);

/// Index into `Vm::strings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrIdx(pub u32);

/// Index into `Vm::globals` — one slot per top-level singleton `object`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalIdx(pub u32);

/// Absolute index into the instruction stream, not a relative offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstrIdx(pub u32);

pub trait ToInstruction {
  fn to_instr(&self) -> Instr;
}

impl ToInstruction for bool {
  fn to_instr(&self) -> Instr {
    if *self {
      Instr::PushTrue
    } else {
      Instr::PushFalse
    }
  }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
  PushConst(ConstIdx),
  PushNull,
  PushTrue,
  PushFalse,
  /// Pushes the current frame's receiver (needed for self-sends: `foo()`).
  PushSelf,

  LoadLocal(SlotIdx),
  StoreLocal(SlotIdx),
  LoadCapture(CaptureIdx),
  StoreCapture(CaptureIdx),

  LoadField(FieldIdx),
  StoreField(FieldIdx),

  LoadGlobal(GlobalIdx),
  StoreGlobal(GlobalIdx),

  /// Discards the top of the operand stack.
  Pop,

  /// Duplicates the top of the operand stack.
  Dup,
  Send {
    method_name: MethodNameIdx,
    arg_count: u8,
    cache_slot: CacheSlotIdx,
  },
  SendSuper {
    method_name: MethodNameIdx,
    arg_count: u8,
    cache_slot: CacheSlotIdx,
    from: ClassId,
  },

  Jump(InstrIdx),
  JumpIfFalse(InstrIdx),
  Return,

  NewInstance {
    class: ClassId,
  },

  RunCtor {
    class: ClassId,
  },
  JumpIfSet {
    bit: u8,
    target: InstrIdx,
  },

  NewArray(ClassId, u32),
  NewSet(ClassId, u32),
  NewClosure(ClosureIdx),

  PushTryHandler(InstrIdx),
  PopTryHandler,
  Throw,
}
