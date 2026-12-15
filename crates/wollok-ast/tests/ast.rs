#[must_use]
fn parse(input: &'_ str) -> Scope {
  Scope::from_tokens(input, TokenStream::new(input)).expect("lex")
}

use wollok_lexer::lexer::TokenStream;

use wollok_ast::{
  ast::{Scope, Stmt},
  expr::{Block, Expr, ExprArray, ExprClass, ExprLit, ExprSet, NewArgs, Spanned, SpannedExpr},
  exprs, ident,
  item::{Item, ItemConst},
  items, stmt,
};

fn lit(n: i64) -> SpannedExpr {
  Spanned::dummy(Expr::Lit(ExprLit { value: n.into() }))
}

/// `const x = new <class>(...)`, as the parser should read it.
fn const_new(class: &str, params: NewArgs) -> Vec<Stmt> {
  vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
    name: "x".into(),
    expr: Box::new(Spanned::dummy(Expr::Class(ExprClass {
      name: class.into(),
      params,
    }))),
  })))]
}

fn named(args: Vec<(&str, SpannedExpr)>) -> NewArgs {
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
  let inner = Spanned::dummy(Expr::Class(ExprClass {
    name: "B".into(),
    params: named(vec![("c", lit(3))]),
  }));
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
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "empty".into(),
      expr: Box::new(Spanned::dummy(Expr::Array(ExprArray { elements: vec![] }))),
    })))]
  );
}

#[test]
fn test_empty_set() {
  let input = "const empty = #{}";
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "empty".into(),
      expr: Box::new(Spanned::dummy(Expr::Set(ExprSet { elements: vec![] }))),
    })))]
  );
}

#[test]
fn test_mixed_type_array() {
  let input = r#"const mixed = [1, "hello", true]"#;
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "mixed".into(),
      expr: Box::new(Spanned::dummy(Expr::Array(ExprArray {
        elements: vec![
          Spanned::dummy(Expr::Lit(ExprLit { value: 1.into() })),
          Spanned::dummy(Expr::Lit(ExprLit {
            value: "hello".into()
          })),
          Spanned::dummy(Expr::Lit(ExprLit { value: true.into() })),
        ],
      }))),
    })))]
  );
}

#[test]
fn test_nested_mixed_collections() {
  let input = r#"const complex = [#{1, 2}, [3, 4], "text"]"#;
  let scope = parse(input);
  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "complex".into(),
      expr: Box::new(Spanned::dummy(Expr::Array(ExprArray {
        elements: vec![
          Spanned::dummy(Expr::Set(ExprSet {
            elements: vec![
              Spanned::dummy(Expr::Lit(ExprLit { value: 1.into() })),
              Spanned::dummy(Expr::Lit(ExprLit { value: 2.into() })),
            ],
          })),
          Spanned::dummy(Expr::Array(ExprArray {
            elements: vec![
              Spanned::dummy(Expr::Lit(ExprLit { value: 3.into() })),
              Spanned::dummy(Expr::Lit(ExprLit { value: 4.into() })),
            ],
          })),
          Spanned::dummy(Expr::Lit(ExprLit {
            value: "text".into()
          })),
        ],
      }))),
    })))]
  );
}

#[test]
fn test_nested_object_instantiation() {
  let input = "const nested = new Outer(new Inner(1, 2), new Another())";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "nested".into(),
      expr: Box::new(Spanned::dummy(Expr::Class(ExprClass {
        name: "Outer".into(),
        params: NewArgs::Positional(vec![
          Spanned::dummy(Expr::Class(ExprClass {
            name: "Inner".into(),
            params: NewArgs::Positional(vec![
              Spanned::dummy(Expr::Lit(ExprLit { value: 1.into() })),
              Spanned::dummy(Expr::Lit(ExprLit { value: 2.into() })),
            ])
          })),
          Spanned::dummy(Expr::Class(ExprClass {
            name: "Another".into(),
            params: NewArgs::Positional(vec![])
          })),
        ])
      })))
    })))]
  );
}

#[test]
fn test_deeply_nested_collections() {
  let input = "const deep = [[[1, 2], [3, 4]], [[5, 6], [7, 8]]]";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "deep".into(),
      expr: Box::new(Spanned::dummy(Expr::Array(ExprArray {
        elements: vec![
          Spanned::dummy(Expr::Array(ExprArray {
            elements: vec![
              Spanned::dummy(Expr::Array(ExprArray {
                elements: vec![
                  Spanned::dummy(Expr::Lit(ExprLit { value: 1.into() })),
                  Spanned::dummy(Expr::Lit(ExprLit { value: 2.into() })),
                ],
              })),
              Spanned::dummy(Expr::Array(ExprArray {
                elements: vec![
                  Spanned::dummy(Expr::Lit(ExprLit { value: 3.into() })),
                  Spanned::dummy(Expr::Lit(ExprLit { value: 4.into() })),
                ],
              })),
            ],
          })),
          Spanned::dummy(Expr::Array(ExprArray {
            elements: vec![
              Spanned::dummy(Expr::Array(ExprArray {
                elements: vec![
                  Spanned::dummy(Expr::Lit(ExprLit { value: 5.into() })),
                  Spanned::dummy(Expr::Lit(ExprLit { value: 6.into() })),
                ],
              })),
              Spanned::dummy(Expr::Array(ExprArray {
                elements: vec![
                  Spanned::dummy(Expr::Lit(ExprLit { value: 7.into() })),
                  Spanned::dummy(Expr::Lit(ExprLit { value: 8.into() })),
                ],
              })),
            ],
          })),
        ],
      }))),
    })))]
  );
}

#[test]
fn test_parenthesized_expressions() {
  let input = "const value = (42)";
  let scope = parse(input);

  assert_eq!(
    *scope,
    vec![Stmt::Item(Spanned::dummy(Item::Const(ItemConst {
      name: "value".into(),
      expr: Box::new(Spanned::dummy(Expr::Lit(ExprLit { value: 42.into() }))),
    })))]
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

  if let [
    Stmt::Item(Spanned {
      node: Item::Object(obj),
      ..
    }),
  ] = scope.as_slice()
  {
    assert_eq!(obj.name, "example");
    assert_eq!(obj.body.len(), 2);

    if let [
      Spanned {
        node: Item::Property(first),
        ..
      },
      Spanned {
        node: Item::Property(second),
        ..
      },
    ] = obj.body.as_slice()
    {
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
  let [
    Stmt::Item(Spanned {
      node: Item::Class(class),
      ..
    }),
  ] = scope.as_slice()
  else {
    panic!("expected a single class, got: {scope:?}");
  };
  class
    .body
    .iter()
    .filter_map(|item| match &item.node {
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

/// The source text each node was parsed from, outermost first.
fn spans_of(input: &str) -> Vec<String> {
  fn block(input: &str, b: &Block, out: &mut Vec<String>) {
    for stmt in &b.stmts {
      if let Stmt::Expr(e) = stmt {
        walk(input, e, out);
      }
    }
  }
  fn walk(input: &str, e: &SpannedExpr, out: &mut Vec<String>) {
    out.push(input[e.span.from..e.span.to].to_owned());
    match &e.node {
      Expr::If(i) => {
        walk(input, &i.condition, out);
        block(input, &i.then, out);
        if let Some(o) = &i.otherwise {
          block(input, o, out);
        }
      }
      Expr::Closure(c) => block(input, &c.body, out),
      Expr::Return(r) => {
        if let Some(v) = &r.value {
          walk(input, v, out);
        }
      }
      Expr::Assign(a) => {
        walk(input, &a.left, out);
        walk(input, &a.right, out);
      }
      Expr::Try(t) => walk(input, &t.expr, out),
      Expr::Class(ExprClass {
        params: NewArgs::Named(args),
        ..
      }) => args.iter().for_each(|(_, v)| walk(input, v, out)),
      Expr::Binary(b) => {
        walk(input, &b.left, out);
        walk(input, &b.right, out);
      }
      Expr::Call(c) => {
        walk(input, &c.callee, out);
        c.args.iter().for_each(|a| walk(input, a, out));
      }
      Expr::Field(f) if !matches!(f.base.node, Expr::Self_) => walk(input, &f.base, out),
      Expr::Unary(u) => walk(input, &u.expr, out),
      Expr::Array(a) => a.elements.iter().for_each(|x| walk(input, x, out)),
      Expr::Class(ExprClass {
        params: NewArgs::Positional(args),
        ..
      }) => args.iter().for_each(|a| walk(input, a, out)),
      _ => {}
    }
  }
  let mut out = vec![];
  for stmt in parse(input).iter() {
    if let Stmt::Expr(e) = stmt {
      walk(input, e, &mut out);
    }
  }
  out
}

#[test]
fn spans_cover_the_text_of_each_node() {
  assert_eq!(spans_of("1 + 2 * 3"), ["1 + 2 * 3", "1", "2 * 3", "2", "3"]);
  assert_eq!(spans_of("(1 + 2) * 3").first().unwrap(), "(1 + 2) * 3");
  assert_eq!(
    spans_of("obj.foo(1, 2)"),
    ["obj.foo(1, 2)", "obj.foo", "obj", "1", "2"]
  );
  assert_eq!(
    spans_of("a.b(1) + 2"),
    ["a.b(1) + 2", "a.b(1)", "a.b", "a", "1", "2"]
  );
  assert_eq!(spans_of("[1, 2]"), ["[1, 2]", "1", "2"]);
  // a trailing comment is not part of the node
  assert_eq!(spans_of("1 + 2 // c"), ["1 + 2", "1", "2"]);
  assert_eq!(spans_of("a.b(1) // c"), ["a.b(1)", "a.b", "a", "1"]);
  assert_eq!(spans_of("if (a) { b } // c"), ["if (a) { b }", "a", "b"]);
  // so is a newline, and a node can span several lines
  assert_eq!(spans_of("a.b(1)\n"), ["a.b(1)", "a.b", "a", "1"]);
  assert_eq!(
    spans_of("a.b(\n  1,\n  2\n)"),
    ["a.b(\n  1,\n  2\n)", "a.b", "a", "1", "2"]
  );
  assert_eq!(spans_of("new A(7)"), ["new A(7)", "7"]);
  assert_eq!(spans_of("!ok"), ["!ok", "ok"]);
  assert_eq!(
    spans_of("if (a) b else c"),
    ["if (a) b else c", "a", "b", "c"]
  );
  assert_eq!(
    spans_of("if (a) { b } else { c }"),
    ["if (a) { b } else { c }", "a", "b", "c"]
  );
  assert_eq!(spans_of("if (a) { b }"), ["if (a) { b }", "a", "b"]);
  assert_eq!(spans_of("x = 1 + 2"), ["x = 1 + 2", "x", "1 + 2", "1", "2"]);
  assert_eq!(
    spans_of("{ n => n + 1 }"),
    ["{ n => n + 1 }", "n + 1", "n", "1"]
  );
  assert_eq!(spans_of("n => n"), ["n => n", "n"]);
  assert_eq!(spans_of("return 1"), ["return 1", "1"]);
  assert_eq!(spans_of("try a.b()"), ["try a.b()", "a.b()", "a.b", "a"]);
  assert_eq!(
    spans_of("new A(x = 1, y = 2)"),
    ["new A(x = 1, y = 2)", "1", "2"]
  );
  // `-x` is `0 - x`: the synthetic 0 points at the sign
  assert_eq!(spans_of("-x"), ["-x", "-", "x"]);
}

#[test]
fn item_spans_cover_their_text() {
  let src = "class A inherits B {\n  property x = 1 // c\n  override method f() = 2 // c\n  method g() { return 3 } // c\n}\nobject o { method h() = 4 }\nconst k = 5 // c\n";
  let text = |s: wollok_lexer::token::Span| &src[s.from..s.to];
  let scope = parse(src);
  let [Stmt::Item(class), Stmt::Item(object), Stmt::Item(konst)] = scope.as_slice() else {
    panic!("expected three items, got {scope:?}");
  };
  assert!(text(class.span).starts_with("class A") && text(class.span).ends_with('}'));
  assert_eq!(text(object.span), "object o { method h() = 4 }");
  assert_eq!(text(konst.span), "const k = 5");
  let Item::Class(c) = &class.node else {
    panic!()
  };
  let members: Vec<_> = c.body.iter().map(|i| text(i.span)).collect();
  assert_eq!(
    members,
    [
      "property x = 1",
      "override method f() = 2",
      "method g() { return 3 }"
    ]
  );
}
