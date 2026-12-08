//! Hand-assembled bytecode, only for what running Wollok source can't observe.
//! Behaviour is covered in `wollok-std/tests/eval.rs`.

use hashbrown::HashMap;

use wollok_vm::bytecode::{Instr, SlotIdx};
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
  let class = program.classes.define("Counter", 1, None, vtable);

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
        arg_count: 0,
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
