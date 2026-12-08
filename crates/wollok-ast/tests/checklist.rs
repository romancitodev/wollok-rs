//! Items on the "Terminar el Parsing" checklist (github issue #1) that
//! nothing runs yet. Most only need to parse without panicking. See
//! tests/ast.rs for exact ASTs.

use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, ItemClass},
};
use wollok_lexer::lexer::TokenStream;

fn parse(input: &str) -> Scope {
  Scope::from_tokens(input, TokenStream::new(input)).expect("lex")
}

fn parse_class(input: &str) -> ItemClass {
  match parse(input).first() {
    Some(Stmt::Item(Item::Class(class))) => class.clone(),
    other => panic!("expected a class, got {other:?}"),
  }
}

#[test]
fn inheritance() {
  let class = parse_class("class Hijo inherits Base { }");
  assert_eq!(class.superclass, Some(vec!["Base".to_string()]));
}

#[test]
fn super_call() {
  parse(
    r#"class Hijo inherits Base {
            override method saludo() = super.saludo() + "!"
            method ctor() = super()
        }"#,
  );
}

#[test]
fn abstract_methods() {
  parse(
    r"abstract class Figura {
            abstract method area()
            method mostrarInfo() { return area() }
        }",
  );
}

#[test]
fn fallible_methods() {
  parse("class C { fallible method riesgoso() = false }");
}

#[test]
fn if_expression() {
  parse(r#"const mensaje = if (18 >= 18) "Adulto" else "Menor""#);
}

#[test]
fn if_else_if_chain_with_blocks() {
  parse(
    r#"object o {
            method evaluar(n) {
                if (n > 0) {
                    return "positivo"
                } else if (n < 0) {
                    return "negativo"
                } else {
                    return "cero"
                }
            }
        }"#,
  );
}

#[test]
fn try_expression() {
  parse("const resultado = try operacionRiesgosa()");
  parse(
    r"const resultado = try {
            const x = operacionRiesgosa()
            x + 1
        }",
  );
  parse(
    r"const resultado = try {
            operacionRiesgosa()
        } catch e {
            0
        }",
  );
}

#[test]
fn closures() {
  parse(
    r"const a = n => n * 2
        const b = (x, y) => x + y
        const c = () => 0
        const d = numeros.filter({ n => n.even() })
        const e = numeros.fold(0, { acc, n => acc + n })",
  );
}

#[test]
fn imports() {
  parse("import trenes.*");
  parse("import a.b.c");
}

#[test]
fn mixins() {
  parse("mixin Volador { method volar() = \"volando\" }");
  let class = parse_class("class Persona with Volador, Nadador { }");
  assert_eq!(
    class.mixins,
    Some(vec!["Volador".to_string(), "Nadador".to_string()])
  );
}
