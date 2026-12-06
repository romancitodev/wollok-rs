use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, Prefix},
};
use wollok_lexer::lexer::TokenStream;
use wollok_vm::{native::PrimitiveKind, vm::Vm};

#[test]
fn every_native_in_core_is_registered() {
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  let src = wollok_std::CORE;
  let scope = Scope::from_tokens(src, TokenStream::new(src));

  let mut checked = 0;
  let mut missing = Vec::new();
  for stmt in scope.iter() {
    let (class, body) = match stmt {
      Stmt::Item(Item::Class(c)) => (&c.name, &c.body),
      Stmt::Item(Item::Object(o)) => (&o.name, &o.body),
      other => panic!("core.wlk solo admite class/object, hay: {other:?}"),
    };
    // Los primitivos se registran por `PrimitiveKind`, el resto por nombre.
    let kind = match class.as_str() {
      "Object" => Some(PrimitiveKind::Object),
      "Number" => Some(PrimitiveKind::Int),
      "Boolean" => Some(PrimitiveKind::Bool),
      "String" => Some(PrimitiveKind::Str),
      _ => None,
    };
    for item in body {
      let Item::PrefixedMethod(m) = item else {
        continue;
      };
      if m.prefix != Prefix::Native {
        continue;
      }
      let name = &m.method.signature.ident;
      let arity = u8::try_from(m.method.signature.params.len()).unwrap();
      let found = match kind {
        Some(kind) => vm.natives.lookup(kind, name, arity),
        None => vm.natives.lookup_class(class, name, arity),
      };
      checked += 1;
      if found.is_none() {
        missing.push(format!("{class}.{name}/{arity}"));
      }
    }
  }
  // Un error léxico hoy produce un scope vacío (D2): sin esto el test pasaría.
  assert!(checked > 0, "core.wlk no declaró ningún nativo");
  assert!(missing.is_empty(), "sin implementación: {missing:?}");
}
