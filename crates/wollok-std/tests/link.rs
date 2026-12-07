use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, Prefix},
};
use wollok_lexer::lexer::TokenStream;
use wollok_vm::vm::Vm;

#[test]
fn every_native_in_core_is_registered() {
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  let src = wollok_std::CORE;
  let scope = Scope::from_tokens(src, TokenStream::new(src)).expect("lex");

  let mut missing = Vec::new();
  for stmt in scope.iter() {
    let (class, body) = match stmt {
      Stmt::Item(Item::Class(c)) => (&c.name, &c.body),
      Stmt::Item(Item::Object(o)) => (&o.name, &o.body),
      other => panic!("core.wlk solo admite class/object, hay: {other:?}"),
    };
    // Los primitivos se registran por `PrimitiveKind`, el resto por nombre.
    let kind = class.as_str();
    for item in body {
      let Item::PrefixedMethod(m) = item else {
        continue;
      };
      if m.prefix != Prefix::Native {
        continue;
      }
      let name = &m.method.signature.ident;
      let arity = u8::try_from(m.method.signature.params.len()).unwrap();
      let found = vm.natives.lookup(kind, name, arity);
      if found.is_none() {
        missing.push(format!("{class}.{name}/{arity}"));
      }
    }
  }
  assert!(missing.is_empty(), "sin implementación: {missing:?}");
}

#[test]
fn core_classes_get_their_fixed_ids() {
  let scope = Scope::empty();
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  wollok_compiler::compile(&scope, &[wollok_std::CORE], &vm.natives).expect("compile");
}
