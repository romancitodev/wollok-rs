use crate::bytecode::{CaptureSource, Instr};
use crate::dispatch::{InlineCacheTable, MethodRef};
use crate::frame::Frame;
use crate::heap::classes::{BOOLEAN, CLOSURE, NUMBER, STRING};
use crate::heap::{ClassId, Heap};
use crate::native;
use crate::program::Program;
use crate::strings::StringTable;
use crate::value::Value;

#[derive(Debug, Default)]
pub struct Vm {
  pub heap: Heap,
  pub caches: InlineCacheTable,
  /// One slot per top-level singleton `object`, reserved at compile time.
  pub globals: Vec<Value>,
  /// Runtime string storage, see `crate::strings::StringTable`.
  pub strings: StringTable,
  /// Native methods, filled in by `wollok_std::install` right after
  /// `Vm::new()`.
  pub natives: native::NativeTable,
  /// Wollok source for builtin singletons (`console`, ...), compiled
  /// alongside the user's own source. See `wollok-std`'s `core.wlk`.
  pub builtin_sources: Vec<&'static str>,
}

impl Vm {
  #[must_use]
  pub fn new() -> Self {
    Self::default()
  }

  pub fn load(&mut self, program: &Program) {
    self.globals = vec![Value::Null; program.globals as usize];
    self.strings = program.strings.clone();
    self.caches = InlineCacheTable::default();
    for _ in 0..program.cache_slots {
      self.caches.reserve_slot();
    }
  }

  #[must_use]
  pub fn class_of(&self, value: Value) -> Option<ClassId> {
    match value {
      Value::Object(obj) => Some(self.heap.class_of(obj)),
      Value::Int(_) | Value::Float(_) => Some(NUMBER),
      Value::Bool(_) => Some(BOOLEAN),
      Value::Closure(_) => Some(CLOSURE),
      Value::Str(_) => Some(STRING),
      Value::Null => None,
    }
  }

  /// Runs one method to completion and returns its result. Recurses on
  /// every `Send`.
  ///
  /// # Panics
  /// On any bytecode invariant violation, and on the instructions not
  /// wired yet (`NewArray`, `NewSet`, `NewClosure`, try/catch, `SendSuper`).
  #[allow(clippy::too_many_lines)] // one match arm per opcode, splitting it up would hurt more than help
  pub fn run_method(
    &mut self,
    program: &Program,
    method_ref: MethodRef,
    receiver: Value,
    args: Vec<Value>,
  ) -> Value {
    if let MethodRef::Native(idx) = method_ref {
      let _span = tracing::trace_span!(target: "wollok_vm::bytecode", "native",
        name = %{
          let (class, name) = self.natives.name(idx);
          format!("{class}.{name}/{}", args.len())
        }
      )
      .entered();
      let function = self.natives.get(idx);
      return function(self, program, receiver, &args);
    }
    let method = program.methods.get(method_ref);
    let _span = tracing::trace_span!(target: "wollok_vm::bytecode", "method",
      name = %{
        let name = program.selectors.name_of(method.selector);
        match self.class_of(receiver) {
          Some(class) => format!("{}.{name}/{}", program.classes.method_owner(class, method.selector, method_ref), method.arity),
          None => format!("{name}/{}", method.arity),
        }
      }
    ).entered();

    let mut locals = args;
    locals.resize(locals.len() + method.extra_locals as usize, Value::Null);
    self.run_frame(program, &method.code, Frame::new(receiver, locals))
  }

  #[allow(clippy::too_many_lines)]
  fn run_frame(&mut self, program: &Program, code: &[Instr], mut frame: Frame) -> Value {
    loop {
      let instr = &code[frame.ip];
      tracing::trace!(target: "wollok_vm::bytecode", "{:04}  {:?}", frame.ip, instr);
      frame.ip += 1;

      match instr {
        Instr::Dup => {
          let value = frame.pop();
          frame.push(value);
          frame.push(value);
        }
        Instr::PushConst(idx) => frame.push(program.consts[idx.0 as usize]),
        Instr::PushNull => frame.push(Value::Null),
        Instr::PushTrue => frame.push(Value::from(true)),
        Instr::PushFalse => frame.push(Value::from(false)),
        Instr::PushSelf => frame.push(frame.receiver),

        Instr::LoadLocal(slot) => {
          let value = match frame.captured_locals.get(slot) {
            Some(&cell) => self.heap.cell(cell),
            None => frame.locals[slot.0 as usize],
          };
          frame.push(value);
        }
        Instr::StoreLocal(slot) => {
          let value = frame.pop();
          if let Some(&cell) = frame.captured_locals.get(slot) {
            self.heap.set_cell(cell, value);
          } else {
            frame.locals[slot.0 as usize] = value;
          }
        }
        Instr::LoadCapture(idx) => {
          let closure = self.heap.closure(frame.closure.expect("closure frame"));
          frame.push(self.heap.cell(closure.captures[idx.0 as usize]));
        }
        Instr::StoreCapture(idx) => {
          let closure = self.heap.closure(frame.closure.expect("closure frame"));
          self
            .heap
            .set_cell(closure.captures[idx.0 as usize], frame.pop());
        }

        Instr::LoadField(field) => {
          let obj = frame
            .receiver
            .as_object()
            .expect("LoadField outside a method running on an object receiver");
          frame.push(self.heap.read_field(obj, *field));
        }
        Instr::StoreField(field) => {
          let value = frame.pop();
          let obj = frame
            .receiver
            .as_object()
            .expect("StoreField outside a method running on an object receiver");
          self.heap.write_field(obj, *field, value);
        }

        Instr::LoadGlobal(idx) => frame.push(self.globals[idx.0 as usize]),
        Instr::StoreGlobal(idx) => {
          let value = frame.pop();
          self.globals[idx.0 as usize] = value;
        }

        Instr::Pop => {
          frame.pop();
        }

        Instr::Send {
          method_name,
          arg_count,
          cache_slot,
        } => {
          let selector_name = program.selectors.name_of(*method_name);
          let mut call_args = vec![Value::Null; *arg_count as usize];
          for slot in call_args.iter_mut().rev() {
            *slot = frame.pop();
          }
          let receiver_v = frame.pop();

          if let Value::Closure(reference) = receiver_v
            && selector_name == "apply"
          {
            let instance = self.heap.closure(reference);
            let def = &program.closures[instance.definition.0 as usize];
            assert_eq!(def.arity as usize, call_args.len(), "wrong arity for apply");

            call_args.resize(call_args.len() + def.extra_locals as usize, Value::Null);
            let mut child = Frame::new(instance.receiver, call_args);
            child.closure = Some(reference);
            let _span = tracing::trace_span!(target: "wollok_vm::bytecode", "closure",
              name = %format_args!("#{}.apply/{}", instance.definition.0, def.arity)
            )
            .entered();
            let result = self.run_frame(program, &def.code, child);
            frame.push(result);
            continue;
          }

          let class = self
            .class_of(receiver_v)
            .unwrap_or_else(|| panic!("Null does not understand #{selector_name}"));

          let class_name = program.classes.name_of(class);

          let method = self
            .caches
            .get(*cache_slot)
            .lookup(class)
            .unwrap_or_else(|| {
              let m = program
                .classes
                .lookup(class, *method_name)
                .unwrap_or_else(|| panic!("{class_name} does not understand #{selector_name}"));
              self.caches.get_mut(*cache_slot).store(class, m);
              m
            });

          let result = self.run_method(program, method, receiver_v, call_args);
          frame.push(result);
        }

        Instr::Jump(target) => frame.ip = target.0 as usize,
        Instr::JumpIfFalse(target) => {
          let value = frame.pop();
          let cond = value.as_bool().expect("JumpIfFalse on a non-boolean value");
          if !cond {
            frame.ip = target.0 as usize;
          }
        }
        Instr::Return => return frame.pop(),

        Instr::NewInstance { class } => {
          let field_count = program.classes.field_count(*class);
          let obj = self
            .heap
            .alloc(*class, vec![Value::Null; field_count as usize]);
          frame.push(Value::from(obj));
        }

        Instr::NewArray(class, size) => {
          let mut elements = vec![Value::Null; *size as usize];
          for slot in elements.iter_mut().rev() {
            *slot = frame.pop();
          }
          let obj = self.heap.alloc(*class, elements);
          frame.push(Value::from(obj));
        }

        Instr::RunCtor { class } => {
          let n = program.classes.field_count(*class) as usize;
          let mut args = vec![Value::Null; n + 1];

          for slot in args.iter_mut().rev() {
            *slot = frame.pop();
          }

          let obj = frame.pop();
          let ctor = program.classes.ctor(*class).expect("class has no ctor");
          self.run_method(program, ctor, obj, args);
          frame.push(obj);
        }

        Instr::JumpIfSet { bit, target } => {
          let mask = frame.locals[0].as_int().expect("local 0 is not an int");
          if (mask >> bit) & 1 == 1 {
            frame.ip = target.0 as usize;
          }
        }

        Instr::SendSuper {
          method_name,
          arg_count,
          cache_slot,
          from,
        } => {
          let selector_name = program.selectors.name_of(*method_name);
          let mut call_args = vec![Value::Null; *arg_count as usize];
          for slot in call_args.iter_mut().rev() {
            *slot = frame.pop();
          }
          let receiver_v = frame.pop();

          let class = program
            .classes
            .superclass(*from)
            .unwrap_or_else(|| panic!("{} has no superclass", program.classes.name_of(*from)));
          let class_name = program.classes.name_of(class);
          let method = self
            .caches
            .get(*cache_slot)
            .lookup(class)
            .unwrap_or_else(|| {
              let m = program
                .classes
                .lookup(class, *method_name)
                .unwrap_or_else(|| panic!("{class_name} does not understand #{selector_name}"));
              self.caches.get_mut(*cache_slot).store(class, m);
              m
            });

          let result = self.run_method(program, method, receiver_v, call_args);
          frame.push(result);
        }
        Instr::NewClosure(id) => {
          let sources = &program.closures[id.0 as usize].externals;
          let captures = sources
            .iter()
            .map(|source| match source {
              CaptureSource::ParentLocal(slot) => *frame
                .captured_locals
                .entry(*slot)
                .or_insert_with(|| self.heap.alloc_cell(frame.locals[slot.0 as usize])),
              CaptureSource::ParentCapture(idx) => {
                self
                  .heap
                  .closure(frame.closure.expect("closure frame"))
                  .captures[idx.0 as usize]
              }
            })
            .collect();
          let closure = self
            .heap
            .alloc_capturing_closure(*id, frame.receiver, captures);
          frame.push(Value::Closure(closure));
        }
        other => todo!("instruction not implemented yet: {other:?}"),
      }
    }
  }

  /// Sends `selector` to `receiver`, for native methods calling back
  /// into user code. No cache, always resolves from scratch.
  ///
  /// # Panics
  /// If `receiver` doesn't understand `selector`/this arity.
  pub fn send(
    &mut self,
    program: &Program,
    receiver: Value,
    selector: &str,
    args: Vec<Value>,
  ) -> Value {
    let arity = u8::try_from(args.len()).expect("more than 255 args");
    let class = self
      .class_of(receiver)
      .unwrap_or_else(|| panic!("Null does not understand #{selector}"));
    let classname = program.classes.name_of(class);

    let method = program
      .selectors
      .id_of(selector, arity)
      .and_then(|s| program.classes.lookup(class, s))
      .unwrap_or_else(|| panic!("{classname} does not understand #{selector}"));

    self.run_method(program, method, receiver, args)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn class_of_covers_every_value_variant() {
    let mut vm = Vm::new();
    let object = Value::from(vm.heap.alloc(ClassId(7), vec![]));
    let text = Value::from(vm.strings.intern("hola"));

    assert_eq!(vm.class_of(object), Some(ClassId(7)));
    assert_eq!(vm.class_of(Value::from(1i64)), Some(NUMBER));
    assert_eq!(vm.class_of(Value::from(1.5f64)), Some(NUMBER));
    assert_eq!(vm.class_of(Value::from(true)), Some(BOOLEAN));
    assert_eq!(vm.class_of(text), Some(STRING));
    assert_eq!(vm.class_of(Value::Null), None);
  }
}
