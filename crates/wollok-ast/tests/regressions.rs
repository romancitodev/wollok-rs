//! Regressions found by running every `wollok` fenced code block in
//! docs/*.md through the real parser instead of trusting that "the feature
//! is done".

use wollok_ast::ast::Scope;
use wollok_lexer::lexer::TokenStream;

fn parse(input: &str) -> Scope {
  Scope::from_tokens(input, TokenStream::new(input)).expect("lex")
}

#[test]
fn multiline_array_literal() {
  assert_eq!(
    parse("const t = [\n  [1, 2],\n  [3],\n]"),
    parse("const t = [[1, 2], [3]]")
  );
}

#[test]
fn multiline_method_chain() {
  assert_eq!(
    parse("const r = numeros\n  .filter(n => n > 2)\n  .map(n => n * 3)"),
    parse("const r = numeros.filter(n => n > 2).map(n => n * 3)")
  );
}

#[test]
fn inline_body_on_next_line() {
  // The real bug: this used to silently produce an EMPTY method body
  // instead of erroring or parsing the expression.
  assert_eq!(
    parse("object a { method f(x) =\n    x.g(x)\n}"),
    parse("object a { method f(x) = x.g(x) }")
  );
}

#[test]
fn brace_closure_without_arrow() {
  parse("const r = {2 + 5}.apply()");
}

#[test]
fn closure_with_multi_statement_block_body() {
  parse(
    r"object contador {
            let valor = 0
            method incrementador() = () => {
                valor = valor + 1
                return valor
            }
        }",
  );
}

#[test]
fn parse_indent_and_operations() {
  assert_eq!(parse("a - 1"), parse("a-1"));
}

#[test]
fn negative_literals_still_parse() {
  parse("foo.bar(-5)");
  parse("-2.5");
  assert_eq!(parse("a - -1"), parse("a-(-1)"));
}

#[test]
fn float_numbers_with_decimal() {
  parse("1.0.foo()");
}

#[test]
fn comments_between_and_after_members() {
  for kind in ["object a", "class A"] {
    assert_eq!(
      parse(&format!(
        "{kind} {{
          method f() = 1
          // entre dos
          method g() = 2

          // antes de cerrar
        }}"
      )),
      parse(&format!("{kind} {{\n method f() = 1\n method g() = 2\n }}"))
    );
  }
}

#[test]
fn pow_is_right_associative_and_binds_tighter_than_modulo() {
  // nothing implements `**` yet, so this can't be checked by running it
  assert_eq!(parse("2 ** 3 ** 2"), parse("2 ** (3 ** 2)"));
  assert_eq!(parse("2 ** 3 % 2"), parse("(2 ** 3) % 2"));
}

#[test]
fn an_identifier_in_parens_or_braces_is_not_always_a_closure() {
  // `(a ...` and `{ a ...` look like a signature until the arrow is missing
  assert_eq!(parse("const r = (a + 1)"), parse("const r = a + 1"));
  assert_eq!(parse("const r = (a) * 2"), parse("const r = a * 2"));
  assert_eq!(parse("const r = { a + 1 }"), parse("const r = () => a + 1"));
}
