//! Hand-assembled bytecode, only for what running Wollok source can't observe.
//! Behaviour is covered in `wollok-std/tests/eval.rs`.

use hashbrown::HashMap;

use wollok_vm::bytecode::{ConstIdx, Instr, InstrIdx, SlotIdx};
use wollok_vm::heap::FieldIdx;
use wollok_vm::method::Method;
use wollok_vm::program::Program;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

// Counter: one field, setValue(v), value().
fn counter_class(
  program: &mut Program,
) -> (
  wollok_vm::heap::ClassId,
  wollok_vm::bytecode::MethodNameIdx,
  wollok_vm::bytecode::MethodNameIdx,
) {
  let set_value = program.selectors.intern("setValue", 1);
  let value = program.selectors.intern("value", 0);

  let set_value_method = program.methods.define(Method {
    selector: set_value,
    arity: 1,
    extra_locals: 0,
    code: vec![
      Instr::LoadLocal(SlotIdx(0)),
      Instr::StoreField(FieldIdx(0)),
      Instr::PushNull,
      Instr::Return,
    ],
  });

  let value_method = program.methods.define(Method {
    selector: value,
    arity: 0,
    extra_locals: 0,
    code: vec![Instr::LoadField(FieldIdx(0)), Instr::Return],
  });

  let mut vtable = HashMap::new();
  vtable.insert(set_value, set_value_method);
  vtable.insert(value, value_method);
  let class = program.classes.define("Counter", 1, None, vtable, None);

  (class, set_value, value)
}

#[test]
fn the_call_site_inline_cache_gets_populated_after_the_first_send() {
  let mut vm = Vm::new();
  let mut program = Program::default();
  let (counter_class, _set_value, value) = counter_class(&mut program);

  let value_slot = vm.caches.reserve_slot();
  let get_value = program.methods.define(Method {
    selector: value,
    arity: 0,
    extra_locals: 1,
    code: vec![
      Instr::NewInstance {
        class: counter_class,
      },
      Instr::StoreLocal(SlotIdx(0)),
      Instr::LoadLocal(SlotIdx(0)),
      Instr::Send {
        method_name: value,
        arg_count: 0,
        cache_slot: value_slot,
      },
      Instr::Return,
    ],
  });

  assert_eq!(
    vm.caches.get(value_slot).lookup(counter_class),
    None,
    "cache should start empty"
  );

  vm.run_method(&program, get_value, Value::Null, vec![]);

  assert!(
    vm.caches.get(value_slot).lookup(counter_class).is_some(),
    "the Send should have populated the cache for Counter"
  );
}

// Point: two fields with defaults 100 and 200, built the way `compile_ctor`
// does it: store the received values, then run the default of each field
// whose bit in the mask (local 0) is not set.
fn point_class(program: &mut Program) -> wollok_vm::heap::ClassId {
  let ctor_name = program.selectors.intern("<init:Point>", 0);
  program.consts.push(Value::from(100_i64));
  program.consts.push(Value::from(200_i64));
  let default_x = ConstIdx(u32::try_from(program.consts.len() - 2).unwrap());
  let default_y = ConstIdx(u32::try_from(program.consts.len() - 1).unwrap());

  let ctor = program.methods.define(Method {
    selector: ctor_name,
    arity: 3,
    extra_locals: 0,
    code: vec![
      Instr::LoadLocal(SlotIdx(1)),
      Instr::StoreField(FieldIdx(0)),
      Instr::LoadLocal(SlotIdx(2)),
      Instr::StoreField(FieldIdx(1)),
      Instr::JumpIfSet {
        bit: 0,
        target: InstrIdx(7),
      },
      Instr::PushConst(default_x),
      Instr::StoreField(FieldIdx(0)),
      Instr::JumpIfSet {
        bit: 1,
        target: InstrIdx(10),
      },
      Instr::PushConst(default_y),
      Instr::StoreField(FieldIdx(1)),
      Instr::PushNull,
      Instr::Return,
    ],
  });

  program
    .classes
    .define("Point", 2, Some(ctor), HashMap::new(), None)
}

// `new Point(...)` with the given mask and field values; returns the fields.
fn run_new_point(mask: i64, x: Value, y: Value) -> Vec<Value> {
  let mut vm = Vm::new();
  let mut program = Program::default();
  let class = point_class(&mut program);

  program.consts.push(Value::from(mask));
  let mask_idx = ConstIdx(u32::try_from(program.consts.len() - 1).unwrap());
  program.consts.push(x);
  let x_idx = ConstIdx(u32::try_from(program.consts.len() - 1).unwrap());
  program.consts.push(y);
  let y_idx = ConstIdx(u32::try_from(program.consts.len() - 1).unwrap());

  let main = program.methods.define(Method {
    selector: program.selectors.intern("main", 0),
    arity: 0,
    extra_locals: 0,
    code: vec![
      Instr::NewInstance { class },
      Instr::PushConst(mask_idx),
      Instr::PushConst(x_idx),
      Instr::PushConst(y_idx),
      Instr::RunCtor { class },
      Instr::Return,
    ],
  });

  let obj = vm.run_method(&program, main, Value::Null, vec![]);
  vm.heap.fields(obj.as_object().unwrap()).to_vec()
}

#[test]
fn run_ctor_keeps_given_fields_and_defaults_the_rest() {
  // bit 0 set: x comes from the caller, y falls back to its default.
  let fields = run_new_point(0b01, Value::from(7_i64), Value::Null);
  assert_eq!(fields, vec![Value::from(7_i64), Value::from(200_i64)]);

  // bit 1 set: the other way around.
  let fields = run_new_point(0b10, Value::Null, Value::from(9_i64));
  assert_eq!(fields, vec![Value::from(100_i64), Value::from(9_i64)]);
}

#[test]
fn run_ctor_with_an_empty_mask_runs_every_default() {
  let fields = run_new_point(0, Value::Null, Value::Null);
  assert_eq!(fields, vec![Value::from(100_i64), Value::from(200_i64)]);
}

#[test]
fn run_ctor_with_a_full_mask_runs_no_default() {
  let fields = run_new_point(0b11, Value::from(1_i64), Value::from(2_i64));
  assert_eq!(fields, vec![Value::from(1_i64), Value::from(2_i64)]);
}
