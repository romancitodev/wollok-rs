#[must_use]
fn parse(input: &'_ str) -> Scope {
  Scope::from_tokens(input, TokenStream::new(input)).expect("lex")
}

use wollok_lexer::lexer::TokenStream;

use wollok_ast::{
  ast::{Scope, Stmt},
  expr::{Expr, ExprArray, ExprClass, ExprLit, ExprSet, NewArgs},
  exprs, ident,
  item::{Item, ItemConst},
  items, stmt,
};

fn lit(n: i64) -> Expr {
  Expr::Lit(ExprLit { value: n.into() })
}

/// `const x = new <class>(...)`, as the parser should read it.
fn const_new(class: &str, params: NewArgs) -> Vec<Stmt> {
  vec![Stmt::Item(Item::Const(ItemConst {
    name: "x".into(),
    expr: Box::new(Expr::Class(ExprClass {
      name: class.into(),
      params,
    })),
  }))]
}

fn named(args: Vec<(&str, Expr)>) -> NewArgs {
  NewArgs::Named(args.into_iter().map(|(n, e)| (n.to_string(), e)).collect())
}

#[test]
fn new_with_named_arguments() {
  assert_eq!(
    *parse("const x = new A(a = 1, b = 2)"),
    const_new("A", named(vec![("a", lit(1)), ("b", lit(2))]))
  );
}

#[test]
fn named_arguments_can_nest_and_span_lines() {
  let inner = Expr::Class(ExprClass {
    name: "B".into(),
    params: named(vec![("c", lit(3))]),
  });
  assert_eq!(
    *parse("const x = new A(\n  a = new B(c = 3),\n  b = 2\n)"),
    const_new("A", named(vec![("a", inner), ("b", lit(2))]))
  );
}

#[test]
fn test_array_parse() {
  let input = "const items = [1, 2, 3]";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![stmt!(@item items!(@const "items", Box::new(
        exprs!(@array [exprs!(@lit 1), exprs!(@lit 2), exprs!(@lit 3)])
    )))]
  );
}

#[test]
fn test_object_with_assignment_in_method() {
  let input = r"object foo {
  let a = 1
  method do() {
    a = 2
  }
}";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![stmt!(@item items!(@object "foo", [
      items!(@let "a", Box::new(exprs!(@lit 1))),
      items!(@method "do", vec![], vec![
        stmt!(@expr exprs!(@assign exprs!(@field "a", exprs!(@self)), exprs!(@lit 2)))
      ], false)
    ]))]
  );
}

#[test]
fn test_set_parse() {
  let input = "const numbers = #{1, 2, 3}";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![stmt!(@item items!(@const "numbers", Box::new(
      exprs!(@set [exprs!(@lit 1), exprs!(@lit 2), exprs!(@lit 3)])
    )))]
  );
}

#[test]
fn test_method_signature_parsing() {
  let input = r"object calculator {
            method add(a, b) = 42
        }";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![stmt!(@item items!(@object "calculator", [
      items!(@method "add", vec![
        ident!("a"),
        ident!("b"),
      ], vec![
         stmt!(@expr exprs!(@lit 42))
      ], true)
    ]))],
  );
}

#[test]
fn test_empty_array() {
  let input = "const empty = []";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "empty".into(),
      expr: Box::new(Expr::Array(ExprArray { elements: vec![] })),
    }))]
  );
}

#[test]
fn test_empty_set() {
  let input = "const empty = #{}";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "empty".into(),
      expr: Box::new(Expr::Set(ExprSet { elements: vec![] })),
    }))]
  );
}

#[test]
fn test_mixed_type_array() {
  let input = r#"const mixed = [1, "hello", true]"#;
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "mixed".into(),
      expr: Box::new(Expr::Array(ExprArray {
        elements: vec![
          Expr::Lit(ExprLit { value: 1.into() }),
          Expr::Lit(ExprLit {
            value: "hello".into()
          }),
          Expr::Lit(ExprLit { value: true.into() }),
        ],
      })),
    }))]
  );
}

#[test]
fn test_nested_mixed_collections() {
  let input = r#"const complex = [#{1, 2}, [3, 4], "text"]"#;
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "complex".into(),
      expr: Box::new(Expr::Array(ExprArray {
        elements: vec![
          Expr::Set(ExprSet {
            elements: vec![
              Expr::Lit(ExprLit { value: 1.into() }),
              Expr::Lit(ExprLit { value: 2.into() }),
            ],
          }),
          Expr::Array(ExprArray {
            elements: vec![
              Expr::Lit(ExprLit { value: 3.into() }),
              Expr::Lit(ExprLit { value: 4.into() }),
            ],
          }),
          Expr::Lit(ExprLit {
            value: "text".into()
          }),
        ],
      })),
    }))]
  );
}

#[test]
fn test_nested_object_instantiation() {
  let input = "const nested = new Outer(new Inner(1, 2), new Another())";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "nested".into(),
      expr: Box::new(Expr::Class(ExprClass {
        name: "Outer".into(),
        params: NewArgs::Positional(vec![
          Expr::Class(ExprClass {
            name: "Inner".into(),
            params: NewArgs::Positional(vec![
              Expr::Lit(ExprLit { value: 1.into() }),
              Expr::Lit(ExprLit { value: 2.into() }),
            ])
          }),
          Expr::Class(ExprClass {
            name: "Another".into(),
            params: NewArgs::Positional(vec![])
          }),
        ])
      }))
    }))]
  );
}

#[test]
fn test_deeply_nested_collections() {
  let input = "const deep = [[[1, 2], [3, 4]], [[5, 6], [7, 8]]]";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "deep".into(),
      expr: Box::new(Expr::Array(ExprArray {
        elements: vec![
          Expr::Array(ExprArray {
            elements: vec![
              Expr::Array(ExprArray {
                elements: vec![
                  Expr::Lit(ExprLit { value: 1.into() }),
                  Expr::Lit(ExprLit { value: 2.into() }),
                ],
              }),
              Expr::Array(ExprArray {
                elements: vec![
                  Expr::Lit(ExprLit { value: 3.into() }),
                  Expr::Lit(ExprLit { value: 4.into() }),
                ],
              }),
            ],
          }),
          Expr::Array(ExprArray {
            elements: vec![
              Expr::Array(ExprArray {
                elements: vec![
                  Expr::Lit(ExprLit { value: 5.into() }),
                  Expr::Lit(ExprLit { value: 6.into() }),
                ],
              }),
              Expr::Array(ExprArray {
                elements: vec![
                  Expr::Lit(ExprLit { value: 7.into() }),
                  Expr::Lit(ExprLit { value: 8.into() }),
                ],
              }),
            ],
          }),
        ],
      })),
    }))]
  );
}

#[test]
fn test_parenthesized_expressions() {
  let input = "const value = (42)";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Item::Const(ItemConst {
      name: "value".into(),
      expr: Box::new(Expr::Lit(ExprLit { value: 42.into() })),
    }))]
  );
}

#[test]
fn test_property_declarations() {
  let input = r#"object example {
            property count = 0
            property name = "default"
        }"#;
  let scope = parse(input);

  assert_eq!(scope.len(), 1);

  if let [Stmt::Item(Item::Object(obj))] = scope.as_slice() {
    assert_eq!(obj.name, "example");
    assert_eq!(obj.body.len(), 2);

    if let [Item::Property(first), Item::Property(second)] = obj.body.as_slice() {
      assert_eq!(first.name, "count");
      assert_eq!(second.name, "name");
    } else {
      panic!("Expected two property declarations");
    }
  } else {
    panic!("Expected object statement");
  }
}

/// Name and arity of every method (plain or prefixed) declared in `class C`.
fn signatures(input: &str) -> Vec<(String, usize)> {
  let scope = parse(input);
  let [Stmt::Item(Item::Class(class))] = scope.as_slice() else {
    panic!("expected a single class, got: {scope:?}");
  };
  class
    .body
    .iter()
    .filter_map(|item| match item {
      Item::Method(m) => Some(&m.signature),
      Item::PrefixedMethod(p) => Some(&p.method.signature),
      _ => None,
    })
    .map(|s| (s.ident.clone(), s.params.len()))
    .collect()
}

#[test]
fn test_binary_operators_as_method_names() {
  for op in [
    "+", "-", "*", "/", "%", "**", "<", "<=", ">", ">=", "==", "!=", "&&", "||",
  ] {
    let input = format!("class C {{ method {op}(other) {{ return other }} }}");
    assert_eq!(
      signatures(&input),
      vec![(op.to_owned(), 1)],
      "operator {op}"
    );
  }
}

#[test]
fn test_native_operator_method() {
  let input = "class C {\n  native method ==(other)\n  native method toString()\n}";
  assert_eq!(
    signatures(input),
    vec![("==".to_owned(), 1), ("toString".to_owned(), 0)]
  );
}
