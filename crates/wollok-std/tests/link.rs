use wollok_ast::ast::Scope;
use wollok_lexer::lexer::TokenStream;
use wollok_vm::{heap::ClassId, vm::Vm};

#[test]
fn variadic_natives_are_linked_for_every_used_arity() {
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  let src = r#"console.println("a", "b")
console.println()"#;
  let scope = Scope::from_tokens(src, TokenStream::new(src)).expect("lex");
  let program = wollok_compiler::compile(&scope, &[wollok_std::CORE], &vm.natives)
    .expect("compile")
    .program;
  let console = (0..u32::MAX)
    .map(ClassId)
    .find(|id| program.classes.name_of(*id) == "console")
    .unwrap();

  for arity in [0, 1, 2] {
    let selector = program.selectors.id_of("println", arity).unwrap();
    assert!(
      program.classes.lookup(console, selector).is_some(),
      "println/{arity}"
    );
  }
}
