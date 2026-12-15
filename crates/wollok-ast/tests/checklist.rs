//! Items on the "Terminar el Parsing" checklist (github issue #1) that
//! nothing runs yet. Most only need to parse without panicking. See
//! tests/ast.rs for exact ASTs.

use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, ItemClass, ItemPrefixedMethod, Prefix},
};
use wollok_lexer::{lexer::TokenStream, token::Spanned};

fn parse(input: &str) -> Scope {
  Scope::from_tokens(input, TokenStream::new(input)).expect("lex")
}

fn parse_class(input: &str) -> ItemClass {
  match parse(input).first() {
    Some(Stmt::Item(Spanned {
      node: Item::Class(class),
      ..
    })) => class.clone(),
    other => panic!("expected a class, got {other:?}"),
  }
}

fn prefixed(class: &ItemClass, index: usize) -> &ItemPrefixedMethod {
  match &class.body[index].node {
    Item::PrefixedMethod(method) => method,
    other => panic!("expected a prefixed method at {index}, got {other:?}"),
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
  let class = parse_class(
    "class C {
  fallible method a() = false
  override fallible method b() = false
}",
  );
  assert_eq!(prefixed(&class, 0).prefix, Prefix::Fallible);
  assert_eq!(prefixed(&class, 1).prefix, Prefix::OverrideFallible);
}

#[test]
fn native_methods_have_no_body() {
  let class = parse_class(
    "class C {\n  native method a()\n  override native method b(x)\n  override method c() = 1\n  method d() = 2\n}",
  );
  assert_eq!(class.body.len(), 4);

  let prefixes: Vec<Prefix> = (0..3).map(|i| prefixed(&class, i).prefix.clone()).collect();
  assert_eq!(
    prefixes,
    [Prefix::Native, Prefix::OverrideNative, Prefix::Override]
  );

  assert_eq!(prefixed(&class, 1).method.signature.ident, "b");
  assert_eq!(prefixed(&class, 1).method.signature.params.len(), 1);

  // a bodiless method must not swallow the member that follows it
  assert!(prefixed(&class, 0).method.body.is_none());
  assert!(prefixed(&class, 1).method.body.is_none());
  assert!(prefixed(&class, 2).method.body.is_some());
  assert!(matches!(&class.body[3].node, Item::Method(m) if m.signature.ident == "d"));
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
