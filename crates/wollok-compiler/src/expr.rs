//! Method bodies and expressions to bytecode.

use std::mem;

use hashbrown::{HashMap, HashSet};
use wollok_ast::{
  ast::Stmt,
  expr::{Block, Expr, NewArgs, SpannedExpr},
  item::{Item, ItemMethod},
};
use wollok_common::ast::{BinaryOp, UnaryOp};
use wollok_lexer::token::{Literal, Spanned};
use wollok_vm::{
  bytecode::{
    CaptureIdx, CaptureSource, ClosureIdx, ConstIdx, GlobalIdx,
    Instr::{self, NewClosure},
    InstrIdx, SlotIdx, ToInstruction,
  },
  dispatch::CacheSlotIdx,
  heap::{ClassId, FieldIdx},
  program::{ClosureDef, Program},
  strings::StringTable,
  value::Value,
};

use crate::{class::ClassInfo, error::CompileError};

fn resolve_named<'a>(
  info: &ClassInfo,
  class: &str,
  args: &'a [(String, SpannedExpr)],
) -> Result<Vec<Option<&'a SpannedExpr>>, CompileError> {
  let mut given = vec![None; info.fields.len()];

  for (name, expr) in args {
    let idx = info
      .fields
      .iter()
      .position(|f| f.name == name)
      .ok_or_else(|| CompileError::UnknownField {
        class: class.to_owned(),
        field: name.clone(),
      })?;

    if given[idx].is_some() {
      return Err(CompileError::DuplicateField(name.clone()));
    }

    given[idx] = Some(expr);
  }
  Ok(given)
}

/// Compiles one method (or the synthetic top-level `main`) body into flat
/// bytecode. Locals are a single flat namespace per method (no per-block
/// shadowing) — matches what a stack of slots buys you without a real
/// scope stack, and nothing in this compiler's scope needs shadowing yet.
pub(crate) struct MethodCompiler<'a> {
  selectors: &'a mut wollok_vm::selector::SelectorTable,
  consts: &'a mut Vec<Value>,
  strings: &'a mut StringTable,
  cache_slots: &'a mut u32,
  classes: &'a HashMap<String, ClassInfo<'a>>,
  /// Singleton `object`s, reachable by name from anywhere, not just the
  /// enclosing class/method.
  globals: &'a HashMap<String, GlobalIdx>,
  current_class: Option<&'a ClassInfo<'a>>,
  current_method: Option<&'a ItemMethod>,
  closures: &'a mut Vec<ClosureDef>,
  scopes: Vec<LexicalScope>,
  pub(crate) code: Vec<Instr>,
}

#[derive(Clone, Copy)]
enum Binding {
  Local { slot: SlotIdx, is_const: bool },
  Capture { index: CaptureIdx, is_const: bool },
}

#[derive(Default)]
struct LexicalScope {
  locals: HashMap<String, SlotIdx>,
  const_slots: HashSet<SlotIdx>,
  next: u32,
  captures: Vec<CaptureSource>,
}

impl LexicalScope {
  fn local_binding(&self, name: &str) -> Option<Binding> {
    let slot = *self.locals.get(name)?;
    Some(Binding::Local {
      slot,
      is_const: self.const_slots.contains(&slot),
    })
  }

  fn capture(&mut self, parent: Binding) -> Binding {
    let (source, is_const) = match parent {
      Binding::Local { slot, is_const } => (CaptureSource::ParentLocal(slot), is_const),
      Binding::Capture { index, is_const } => (CaptureSource::ParentCapture(index), is_const),
    };

    let idx = if let Some(idx) = self.captures.iter().position(|e| *e == source) {
      idx
    } else {
      let idx = self.captures.len();
      self.captures.push(source);
      idx
    };

    Binding::Capture {
      index: CaptureIdx(u32::try_from(idx).expect("too many captures")),
      is_const,
    }
  }
}

fn resolve_in(scopes: &mut [LexicalScope], name: &str) -> Option<Binding> {
  let (current, outer) = scopes.split_last_mut()?;
  if let Some(binding) = current.local_binding(name) {
    return Some(binding);
  }

  let parent = resolve_in(outer, name)?;
  Some(current.capture(parent))
}

impl<'n> MethodCompiler<'n> {
  fn resolve_lexical(&mut self, name: &str) -> Option<Binding> {
    resolve_in(&mut self.scopes, name)
  }

  pub(crate) fn new(
    program: &'n mut Program,
    classes: &'n HashMap<String, ClassInfo>,
    globals: &'n HashMap<String, GlobalIdx>,
    current_class: Option<&'n ClassInfo>,
    current_method: Option<&'n ItemMethod>,
    next_slot: u32,
  ) -> Self {
    Self {
      selectors: &mut program.selectors,
      consts: &mut program.consts,
      strings: &mut program.strings,
      cache_slots: &mut program.cache_slots,
      classes,
      globals,
      current_class,
      current_method,
      closures: &mut program.closures,
      scopes: vec![LexicalScope {
        next: next_slot,
        ..LexicalScope::default()
      }],
      code: Vec::default(),
    }
  }
}

impl MethodCompiler<'_> {
  pub(crate) fn emit(&mut self, instr: Instr) -> usize {
    self.code.push(instr);
    self.code.len() - 1
  }

  pub(crate) fn emit_ctor(
    &mut self,
    class: ClassId,
    given: &[Option<&SpannedExpr>],
  ) -> Result<(), CompileError> {
    if given.is_empty() {
      return Ok(());
    }

    let mask = given
      .iter()
      .enumerate()
      .filter(|(_, g)| g.is_some())
      .fold(0, |m, (i, _)| m | (1 << i));
    self.compile_lit(&Literal::Integer(mask));

    for arg in given {
      match arg {
        Some(expr) => self.compile_expr(expr)?,
        None => {
          self.emit(Instr::PushNull);
        }
      }
    }

    self.emit(Instr::RunCtor { class });
    Ok(())
  }

  /// Patches a previously emitted `Jump`/`JumpIfFalse` at `idx` to land
  /// on the next instruction that gets emitted.
  pub(crate) fn patch_to_here(&mut self, idx: usize) {
    let here = InstrIdx(u32::try_from(self.code.len()).unwrap());
    match &mut self.code[idx] {
      Instr::Jump(t) | Instr::JumpIfFalse(t) => *t = here,
      Instr::JumpIfSet { target, .. } => *target = here,
      other => unreachable!("patch_to_here on a non-jump instruction: {other:?}"),
    }
  }

  pub(crate) fn next_slot(&self) -> u32 {
    self.scopes.last().expect("active lexical scope").next
  }

  fn scope_mut(&mut self) -> &mut LexicalScope {
    self.scopes.last_mut().expect("active lexical scope")
  }

  pub(crate) fn declare_local(&mut self, name: String) -> SlotIdx {
    let scope = self.scope_mut();
    let slot = SlotIdx(scope.next);
    scope.next += 1;
    scope.locals.insert(name, slot);
    slot
  }

  fn field_index(&self, name: &str) -> Option<u32> {
    let idx = self
      .current_class?
      .fields
      .iter()
      .position(|f| f.name == name)?;
    Some(u32::try_from(idx).unwrap())
  }

  pub(crate) fn emit_send(&mut self, name: &str, arg_count: u8) {
    let method_name = self.selectors.intern(name, arg_count);
    let cache_slot = CacheSlotIdx(*self.cache_slots);
    *self.cache_slots += 1;
    self.emit(Instr::Send {
      method_name,
      arg_count,
      cache_slot,
    });
  }

  /// Compiles a sequence of statements so it leaves exactly one value on
  /// the stack: the last expression statement's value, or `Null` if the
  /// sequence is empty or ends in a declaration.
  pub(crate) fn compile_block(&mut self, stmts: &[Stmt]) -> Result<(), CompileError> {
    let Some(last) = stmts.len().checked_sub(1) else {
      self.emit(Instr::PushNull);
      return Ok(());
    };

    for (i, stmt) in stmts.iter().enumerate() {
      match stmt {
        Stmt::Expr(expr) => {
          self.compile_expr(expr)?;
          if i != last {
            self.emit(Instr::Pop);
          }
        }
        Stmt::Item(Spanned {
          node: Item::Let(l), ..
        }) => {
          self.compile_expr(&l.expr)?;
          let slot = self.declare_local(l.name.clone());
          self.emit(Instr::StoreLocal(slot));
          if i == last {
            self.emit(Instr::PushNull);
          }
        }
        Stmt::Item(Spanned {
          node: Item::Const(c),
          ..
        }) => {
          self.compile_expr(&c.expr)?;
          let slot = self.declare_local(c.name.clone());
          self.scope_mut().const_slots.insert(slot);
          self.emit(Instr::StoreLocal(slot));
          if i == last {
            self.emit(Instr::PushNull);
          }
        }
        other @ Stmt::Item(_) => {
          return Err(CompileError::Unsupported(format!(
            "statement inside a method body: {other:?}"
          )));
        }
      }
    }
    Ok(())
  }

  /// Every case here must leave exactly one value on the stack.
  pub(crate) fn compile_expr(&mut self, expr: &SpannedExpr) -> Result<(), CompileError> {
    match &expr.node {
      Expr::Lit(lit) => self.compile_lit(&lit.value),
      Expr::Self_ => {
        self.emit(Instr::PushSelf);
      }
      Expr::Paren(paren) => self.compile_expr(&paren.expr)?,
      Expr::Field(field) => self.compile_field_read(&field.base, &field.name)?,
      Expr::Assign(assign) => self.compile_assign(&assign.left, &assign.right)?,
      Expr::Call(call) => self.compile_call(&call.callee, &call.args)?,
      Expr::Class(new_expr) => match &new_expr.params {
        NewArgs::Positional(args) => self.compile_new(&new_expr.name, args)?,
        NewArgs::Named(args) => self.compile_new_named(&new_expr.name, args)?,
      },
      Expr::If(if_expr) => self.compile_if(
        &if_expr.condition,
        &if_expr.then,
        if_expr.otherwise.as_ref(),
      )?,
      Expr::Return(ret) => self.compile_return(ret.value.as_deref())?,
      Expr::Binary(bin) => self.compile_binary(&bin.left, &bin.right, &bin.op)?,
      Expr::Unary(un) => self.compile_unary(&un.op, &un.expr)?,
      Expr::Super_ => self.emit_super()?,
      Expr::Array(arr) => self.compile_array(&arr.elements)?,
      Expr::Closure(c) => self.compile_closure(&c.params, &c.body)?,
      other => return Err(CompileError::Unsupported(format!("expression: {other:?}"))),
    }
    Ok(())
  }

  fn compile_closure(&mut self, params: &[String], body: &Block) -> Result<(), CompileError> {
    let arity = u8::try_from(params.len())
      .map_err(|_| CompileError::Unsupported("more than 255 closure parameters".into()))?;
    self.scopes.push(LexicalScope::default());
    let parent_code = mem::take(&mut self.code);
    for param in params {
      self.declare_local(param.clone());
    }
    let result = self.compile_block(&body.stmts);
    let mut code = mem::replace(&mut self.code, parent_code);
    let scope = self.scopes.pop().expect("closure scope");
    result?;
    code.push(Instr::Return);
    let id = ClosureIdx(u32::try_from(self.closures.len()).unwrap());
    self.closures.push(ClosureDef {
      arity,
      extra_locals: scope.next - u32::from(arity),
      externals: scope.captures,
      code,
    });
    self.emit(NewClosure(id));
    Ok(())
  }

  fn compile_new_named(
    &mut self,
    name: &str,
    args: &[(String, SpannedExpr)],
  ) -> Result<(), CompileError> {
    let info = self
      .classes
      .get(name)
      .ok_or_else(|| CompileError::UndefinedName(name.to_string()))?;
    let given = resolve_named(info, name, args)?;
    let id = info.id;
    let expected = info.init_arity;

    if expected.unwrap_or(0) != 0 {
      return Err(CompileError::InitializeArity {
        class: name.to_string(),
        expected: expected.unwrap_or(0),
        got: 0,
      });
    }
    self.emit(Instr::NewInstance { class: id });
    self.emit_ctor(id, &given)?;
    if expected.is_some() {
      self.emit(Instr::Dup);
      self.emit_send("initialize", 0);
      self.emit(Instr::Pop);
    }
    Ok(())
  }

  fn compile_array(&mut self, arr: &[SpannedExpr]) -> Result<(), CompileError> {
    let class = self.classes.get("Array").expect("Array class not found").id;
    for el in arr {
      self.compile_expr(el)?;
    }
    let count = u32::try_from(arr.len())
      .map_err(|_| CompileError::Unsupported("more than u32::MAX array elements".into()))?;
    self.emit(Instr::NewArray(class, count));
    Ok(())
  }

  fn compile_lit(&mut self, lit: &Literal) {
    match lit {
      Literal::Integer(n) => {
        let idx = ConstIdx(u32::try_from(self.consts.len()).unwrap());
        self.consts.push(Value::from(*n));
        self.emit(Instr::PushConst(idx));
      }
      Literal::Float(n) => {
        let idx = ConstIdx(u32::try_from(self.consts.len()).unwrap());
        self.consts.push(Value::from(*n));
        self.emit(Instr::PushConst(idx));
      }
      Literal::Boolean(b) => {
        self.emit(b.to_instr());
      }
      Literal::Null => {
        self.emit(Instr::PushNull);
      }
      Literal::String(s) => {
        let str_idx = self.strings.intern(s);
        let const_idx = ConstIdx(u32::try_from(self.consts.len()).unwrap());
        self.consts.push(Value::from(str_idx));
        self.emit(Instr::PushConst(const_idx));
      }
    }
  }

  /// A bare `name` (self field/local) or `base.name` (getter send).
  fn compile_field_read(&mut self, base: &SpannedExpr, name: &str) -> Result<(), CompileError> {
    if matches!(base.node, Expr::Self_) {
      self.compile_name_ref(name)
    } else {
      self.compile_expr(base)?;
      self.emit_send(name, 0);
      Ok(())
    }
  }

  /// Resolves a bare name: nearest local first, then a field of the
  /// enclosing class, then a singleton `object` of that name. No
  /// fallback to a zero-arg self-send — Wollok lets a bare name mean
  /// "call this getter method", but this compiler can't tell that apart
  /// from a typo, so it errors instead of guessing.
  fn compile_name_ref(&mut self, name: &str) -> Result<(), CompileError> {
    if let Some(binding) = self.resolve_lexical(name) {
      self.emit(match binding {
        Binding::Local { slot, .. } => Instr::LoadLocal(slot),
        Binding::Capture { index, .. } => Instr::LoadCapture(index),
      });
    } else if let Some(idx) = self.field_index(name) {
      self.emit(Instr::LoadField(FieldIdx(idx)));
    } else if let Some(&slot) = self.globals.get(name) {
      self.emit(Instr::LoadGlobal(slot));
    } else {
      return Err(CompileError::UndefinedName(name.to_string()));
    }
    Ok(())
  }

  fn compile_assign(
    &mut self,
    left: &SpannedExpr,
    right: &SpannedExpr,
  ) -> Result<(), CompileError> {
    let Expr::Field(field) = &left.node else {
      return Err(CompileError::Unsupported(format!(
        "assignment target: {left:?}"
      )));
    };

    if matches!(field.base.node, Expr::Self_) {
      self.compile_expr(right)?;
      if let Some(binding) = self.resolve_lexical(&field.name) {
        let store = match binding {
          Binding::Local {
            slot,
            is_const: false,
          } => Instr::StoreLocal(slot),
          Binding::Capture {
            index,
            is_const: false,
          } => Instr::StoreCapture(index),
          _ => return Err(CompileError::AssignToConst(field.name.clone())),
        };
        self.emit(Instr::Dup);
        self.emit(store);
      } else if let Some(idx) = self.field_index(&field.name) {
        if self
          .current_class
          .is_some_and(|c| c.fields[idx as usize].is_const)
        {
          return Err(CompileError::AssignToConst(field.name.clone()));
        }
        self.emit(Instr::StoreField(FieldIdx(idx)));
        self.emit(Instr::LoadField(FieldIdx(idx)));
      } else {
        return Err(CompileError::UndefinedName(field.name.clone()));
      }
    } else {
      // `base.name = value` desugars to a setter send `base.name=(value)`.
      self.compile_expr(&field.base)?;
      self.compile_expr(right)?;
      self.emit_send(&format!("{}=", field.name), 1);
    }
    Ok(())
  }

  fn emit_super(&mut self) -> Result<(), CompileError> {
    todo!()
  }

  fn emit_super_send(&mut self, name: &str, arg_count: u8) -> Result<(), CompileError> {
    let from = self
      .current_class
      .ok_or_else(|| CompileError::Unsupported("super outside of a class".to_string()))?
      .id;
    let method_name = self.selectors.intern(name, arg_count);
    let cache_slot = CacheSlotIdx(*self.cache_slots);
    *self.cache_slots += 1;
    self.emit(Instr::SendSuper {
      method_name,
      arg_count,
      cache_slot,
      from,
    });
    Ok(())
  }

  /// Compiles a call expression, for example: `foo.bar(gaz)`.
  ///
  /// But this one has a little trick for `super` stuff, because we need to differenciate between:
  /// `super()` itself, and `super.foo(bar)`.
  ///
  ///  why? because of the AST expression:
  ///
  /// ## `super()` emits this:
  /// ```rust,ignore
  /// Expr(Call(ExprCall { callee: Super_, args: [] }))
  /// ```
  ///
  /// ## `super.foo(bar)` emits this:
  /// ```rust,ignore
  /// Expr(Call(ExprCall { callee: Field(ExprField { base: Super_, name: "foo "}), args: [bar] }))
  /// ```
  ///
  /// So, this method needs to handle both cases.
  fn compile_call(
    &mut self,
    callee: &SpannedExpr,
    args: &[SpannedExpr],
  ) -> Result<(), CompileError> {
    match &callee.node {
      Expr::Field(field) => {
        if matches!(field.base.node, Expr::Self_ | Expr::Super_) {
          self.emit(Instr::PushSelf);
        } else {
          self.compile_expr(&field.base)?;
        }
        for arg in args {
          self.compile_expr(arg)?;
        }
        let arg_count = u8::try_from(args.len())
          .map_err(|_| CompileError::Unsupported("more than 255 args".to_string()))?;

        if matches!(field.base.node, Expr::Super_) {
          self.emit_super_send(&field.name, arg_count)?;
        } else {
          self.emit_send(&field.name, arg_count);
        }
        Ok(())
      }
      Expr::Super_ => {
        self.emit(Instr::PushSelf);
        for arg in args {
          self.compile_expr(arg)?;
        }
        let arg_count = u8::try_from(args.len())
          .map_err(|_| CompileError::Unsupported("more than 255 args".to_string()))?;

        let Some(method) = self.current_method else {
          return Err(CompileError::Unsupported(
            "super call outside of method".to_string(),
          ));
        };
        self.emit_super_send(&method.signature.ident, arg_count)?;
        Ok(())
      }
      _ => Err(CompileError::Unsupported(format!(
        "call target: {callee:?}"
      ))),
    }
  }

  fn compile_new(&mut self, name: &str, params: &[SpannedExpr]) -> Result<(), CompileError> {
    if params.iter().any(|arg| matches!(arg.node, Expr::Assign(_))) {
      return Err(CompileError::MixedArgs(name.to_string()));
    }
    let class_id = self
      .classes
      .get(name)
      .ok_or_else(|| CompileError::UndefinedName(name.to_string()))?
      .id;

    let arg_count = u8::try_from(params.len())
      .map_err(|_| CompileError::Unsupported("more than 255 constructor args".to_string()))?;

    let expected = self.classes[name].init_arity;
    if arg_count != expected.unwrap_or(0) {
      return Err(CompileError::InitializeArity {
        class: name.to_string(),
        expected: expected.unwrap_or(0),
        got: params.len(),
      });
    }
    self.emit(Instr::NewInstance { class: class_id });
    let none = vec![None; self.classes[name].fields.len()];
    self.emit_ctor(class_id, &none)?;
    if let Some(n) = expected {
      self.emit(Instr::Dup); // dupping the receiver to pass it to `initialize`
      for param in params {
        self.compile_expr(param)?;
      }
      self.emit_send("initialize", n);
      self.emit(Instr::Pop);
    }

    Ok(())
  }

  fn compile_if(
    &mut self,
    condition: &SpannedExpr,
    then: &Block,
    otherwise: Option<&Block>,
  ) -> Result<(), CompileError> {
    self.compile_expr(condition)?;
    let jump_if_false = self.emit(Instr::JumpIfFalse(InstrIdx(0)));
    self.compile_block(&then.stmts)?;
    let jump_to_end = self.emit(Instr::Jump(InstrIdx(0)));

    self.patch_to_here(jump_if_false);
    match otherwise {
      Some(block) => self.compile_block(&block.stmts)?,
      None => {
        self.emit(Instr::PushNull);
      }
    }
    self.patch_to_here(jump_to_end);
    Ok(())
  }

  fn compile_return(&mut self, value: Option<&SpannedExpr>) -> Result<(), CompileError> {
    match value {
      Some(expr) => self.compile_expr(expr)?,
      None => {
        self.emit(Instr::PushNull);
      }
    }
    self.emit(Instr::Return);
    Ok(())
  }

  fn compile_binary(
    &mut self,
    left: &SpannedExpr,
    right: &SpannedExpr,
    op: &BinaryOp,
  ) -> Result<(), CompileError> {
    match op {
      BinaryOp::And => self.compile_and(left, right),
      BinaryOp::Or => self.compile_or(left, right),
      _ => {
        self.compile_expr(left)?;
        self.compile_expr(right)?;
        self.emit_send(op.as_str(), 1);
        Ok(())
      }
    }
  }

  /// Short-circuiting `&&`: both operands must be booleans (matches the
  /// VM's `JumpIfFalse`, which panics on a non-boolean).
  fn compile_and(&mut self, left: &SpannedExpr, right: &SpannedExpr) -> Result<(), CompileError> {
    self.compile_expr(left)?;
    let jump_if_false = self.emit(Instr::JumpIfFalse(InstrIdx(0)));
    self.compile_expr(right)?;
    let jump_to_end = self.emit(Instr::Jump(InstrIdx(0)));
    self.patch_to_here(jump_if_false);
    self.emit(Instr::PushFalse);
    self.patch_to_here(jump_to_end);
    Ok(())
  }

  fn compile_or(&mut self, left: &SpannedExpr, right: &SpannedExpr) -> Result<(), CompileError> {
    self.compile_expr(left)?;
    let jump_if_false = self.emit(Instr::JumpIfFalse(InstrIdx(0)));
    self.emit(Instr::PushTrue);
    let jump_to_end = self.emit(Instr::Jump(InstrIdx(0)));
    self.patch_to_here(jump_if_false);
    self.compile_expr(right)?;
    self.patch_to_here(jump_to_end);
    Ok(())
  }

  fn compile_unary(&mut self, op: &UnaryOp, expr: &SpannedExpr) -> Result<(), CompileError> {
    self.compile_expr(expr)?;
    match op {
      UnaryOp::Not => self.emit_send("negate", 0),
    }
    Ok(())
  }
}
