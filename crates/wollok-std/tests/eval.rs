//! Source in, result out, through the real lexer, parser, compiler, VM and
//! `core.wlk`. Only observable behaviour, so it survives VM refactors.

use std::fmt::Write;
use wollok_ast::ast::Scope;
use wollok_compiler::{CompileError, Compiled};
use wollok_lexer::lexer::TokenStream;
use wollok_vm::{value::Value, vm::Vm};

fn compile(src: &str) -> (Vm, Result<Compiled, CompileError>) {
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  let scope = Scope::from_tokens(src, TokenStream::new(src)).expect("lex");
  let compiled = wollok_compiler::compile(&scope, &vm.builtin_sources, &vm.natives);
  (vm, compiled)
}

/// The value of the last top-level statement, written as a Wollok literal.
fn eval(src: &str) -> String {
  let (mut vm, compiled) = compile(src);
  let compiled = compiled.expect("compile");
  vm.load(&compiled.program);
  let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);

  if let Some(n) = result.as_int() {
    n.to_string()
  } else if let Some(n) = result.as_float() {
    n.to_string()
  } else if let Some(b) = result.as_bool() {
    b.to_string()
  } else if let Some(idx) = result.as_str_idx() {
    format!("\"{}\"", vm.strings.get(idx))
  } else if result.is_null() {
    "null".to_string()
  } else {
    panic!("the table can't express {result:?}")
  }
}

#[track_caller]
fn check(cases: &[(&str, &str)]) {
  for (src, expected) in cases {
    // Shown by the test runner when a case panics instead of returning.
    eprintln!("case: {src}");
    assert_eq!(eval(src), *expected, "source: {src}");
  }
}

#[test]
fn literals_and_operators() {
  check(&[
    ("", "null"),
    ("null", "null"),
    ("5.5", "5.5"),
    // non commutative operands, so swapped arguments show up
    ("10 - 3", "7"),
    ("7 / 2", "3"),
    ("7 % 3", "1"),
    ("6 * 7", "42"),
    // precedence, associativity, grouping
    ("2 + 3 * 4", "14"),
    ("(2 + 3) * 4", "20"),
    ("10 - 3 - 2", "5"),
    ("100 / 10 / 5", "2"),
    // unary minus, and `a-1` is a subtraction, not `a` then `-1`
    ("-5", "-5"),
    ("let x = 3\n-x", "-3"),
    ("let a = 10\nconst b = a-1\nb", "9"),
    ("1 < 2", "true"),
    ("2 < 1", "false"),
    ("2 <= 2", "true"),
    ("2 > 2", "false"),
    ("2 >= 2", "true"),
    ("3 == 3", "true"),
    ("3 != 3", "false"),
    ("5 == \"5\"", "false"),
    ("!true", "false"),
    ("!(1 > 2)", "true"),
    ("true && false", "false"),
    ("false || true", "true"),
    ("true || false && false", "true"),
    ("1 + 2 < 4 && 2 > 1", "true"),
    // the right side would divide by zero if it ran
    ("false && 1 / 0 == 0", "false"),
    ("true || 1 / 0 == 0", "true"),
  ]);
}

#[test]
fn a_method_with_no_value_returns_null() {
  check(&[
    // the body ends in a declaration, or in a bare `return`
    ("object o { method f() { let x = 1 } }\no.f()", "null"),
    ("object o { method f() { const x = 1 } }\no.f()", "null"),
    ("object o { method f() { return } }\no.f()", "null"),
  ]);
}

#[test]
fn strings_and_to_string() {
  check(&[
    ("\"foo\" + \"bar\"", "\"foobar\""),
    ("\"n=\" + 5", "\"n=5\""),
    ("\"b=\" + true", "\"b=true\""),
    ("5.toString()", "\"5\""),
    ("false.toString()", "\"false\""),
    ("class Ave {} new Ave().toString()", "\"a Ave\""),
    ("console.toString()", "\"a console\""),
    // a user `toString` wins, also when a native asks for it
    (
      "class Ave { override method toString() = \"pio\" } new Ave().toString()",
      "\"pio\"",
    ),
    (
      "class Ave { override method toString() = \"pio\" } \"dice \" + new Ave()",
      "\"dice pio\"",
    ),
    (
      "class Ave { override method toString() = \"pio\" } [new Ave()].toString()",
      "\"[pio]\"",
    ),
  ]);
}

#[test]
fn arrays() {
  check(&[
    ("[].toString()", "\"[]\""),
    ("[1, 2, 3].toString()", "\"[1, 2, 3]\""),
    ("[1 + 1, [true]].toString()", "\"[2, [true]]\""),
    ("const a = [1]\na.add(2)\na.toString()", "\"[1, 2]\""),
  ]);
}

#[test]
fn control_flow_params_and_locals() {
  let sign = "object o {
    method sign(n) {
      if (n > 0) { return \"+\" } else if (n < 0) { return \"-\" }
      return \"0\"
    }
  }\n";

  check(&[
    ("if (true) 1 else 2", "1"),
    ("if (false) 1 else 2", "2"),
    ("if (false) 1", "null"),
    (&format!("{sign}o.sign(5)"), "\"+\""),
    (&format!("{sign}o.sign(-5)"), "\"-\""),
    (&format!("{sign}o.sign(0)"), "\"0\""),
    // params and locals each keep their own slot
    (
      "object o {
        method f(a, b) {
          const c = a - b
          let d = c * 10
          d = d + 1
          return d + a
        }
      }
      o.f(7, 2)",
      "58",
    ),
    (
      "object o { method f(n) = if (n == 0) 0 else n + self.f(n - 1) } o.f(4)",
      "10",
    ),
  ]);
}

#[test]
fn objects_fields_and_messages() {
  check(&[
    // every initializer lands in its own field
    (
      "class P {
        let a = 1
        const b = 2
        property c = 3
        method all() = a * 100 + b * 10 + c
      }
      new P().all()",
      "123",
    ),
    // state persists between messages and is per instance
    (
      "class Counter {
        let n = 0
        method inc() { n = n + 1 }
        method n() = n
      }
      const a = new Counter()
      const b = new Counter()
      a.inc()
      a.inc()
      b.inc()
      a.n() * 10 + b.n()",
      "21",
    ),
    // self sends, with and without `self.`
    (
      "object o {
        method base() = 4
        method explicit() = self.base()
        method implicit() = base()
      }
      o.explicit() * 10 + o.implicit()",
      "44",
    ),
    (
      "class P { property x = 1 } const p = new P() p.x = 5\np.x() * 10 + p.x",
      "55",
    ),
    ("class P { const property x = 7 } new P().x()", "7"),
    // a param or local hides the field of the same name, also when assigned
    (
      "class A {
        let x = 1
        method shadowed(x) { x = x + 10
return x }
        method local() { const x = 9
return x }
        method field() = x
      }
      const a = new A()
      a.shadowed(5) * 1000 + a.local() * 10 + a.field()",
      "15091",
    ),
    // singletons are visible from methods, even if declared later
    (
      "object a { method f() = b.g() }
      object b { const name = \"b\" method g() = name }
      a.f()",
      "\"b\"",
    ),
    // one call site, alternating receiver classes
    (
      "class A { method id() = 1 }
      class B { method id() = 2 }
      object o { method ask(x) = x.id() }
      const a = new A()
      const b = new B()
      o.ask(a) * 1000 + o.ask(b) * 100 + o.ask(a) * 10 + o.ask(b)",
      "1212",
    ),
  ]);
}

#[test]
fn compile_errors() {
  let undefined = |name: &str| CompileError::UndefinedName(name.to_string());
  let duplicate = |name: &str| CompileError::DuplicateClass(name.to_string());
  let dup_field = |name: &str| CompileError::DuplicateField(name.to_string());
  let must_override = |name: &str| CompileError::MustOverride(name.to_string());

  for (src, expected) in [
    ("nope", undefined("nope")),
    ("nope = 1", undefined("nope")),
    ("new Nope()", undefined("Nope")),
    ("object o { method f() = nope } 1", undefined("nope")),
    ("class A {} class A {}", duplicate("A")),
    ("class A {} object A {}", duplicate("A")),
    ("class Object {}", duplicate("Object")),
    (
      "class A { let x = 1
let x = 2 }",
      dup_field("x"),
    ),
    // an inherited field counts too
    (
      "class A { let x = 1 }
class B inherits A { let x = 2 }",
      dup_field("x"),
    ),
    (
      "class A { method f() = 1 }
class B inherits A { method f() = 2 }",
      must_override("f"),
    ),
    // a property's getter is a method too
    (
      "class A { method x() = 1 }
class B inherits A { property x = 2 }",
      must_override("x"),
    ),
  ] {
    assert_eq!(compile(src).1.err(), Some(expected), "source: {src}");
  }

  let (_, native) = compile("class A { native method fly() }");
  assert!(matches!(native, Err(CompileError::MissingNative(_))));

  // `override native` links exactly like `native`: no Rust function, no compile
  assert_eq!(
    compile("class A { method fly() = 1 }\nclass B inherits A { override native method fly() }")
      .1
      .err(),
    Some(CompileError::MissingNative("B.fly/0".to_string())),
  );

  // override needs a parent method with the same name and arity
  for src in [
    "class A { override method f() = 1 }",
    "class A { method f(x) = 1 }\nclass B inherits A { override method f() = 2 }",
  ] {
    assert_eq!(
      compile(src).1.err(),
      Some(CompileError::UnknownOverride("f".to_string())),
      "source: {src}"
    );
  }
}

#[test]
fn unsupported_constructs_are_compile_errors() {
  // each prefix is its own rejection site, so a plain `Unsupported` is not enough
  for (src, site) in [
    ("object o { method f() { class A {} } }", "statement inside"),
    ("1 = 2", "assignment target"),
    (
      "object o { method f() = 1 }
o.f()()",
      "call target",
    ),
  ] {
    let err = compile(src).1.err();
    assert!(
      matches!(&err, Some(CompileError::Unsupported(msg)) if msg.starts_with(site)),
      "source: {src}, got {err:?}"
    );
  }
}

#[test]
fn closure_apply_binds_parameters() {
  check(&[
    ("const f = x => { const y = x + 1\ny * 2 }\nf.apply(3)", "8"),
    ("{ 42 }.apply()", "42"),
    ("const doble = { x => x * 2 }\ndoble.apply(3)", "6"),
    ("const resta = { a, b => a - b }\nresta.apply(9, 4)", "5"),
  ]);
}

#[test]
fn closure_inherits_object_methods() {
  check(&[
    ("const f = { 42 }\nf == f", "true"),
    ("const f = { 42 }\nf != { 42 }", "true"),
    ("{ 42 }.className()", "\"Closure\""),
    ("{ 42 }.toString()", "\"a Closure\""),
  ]);
}

#[test]
fn closure_retains_each_calls_parameter() {
  check(&[(
    r"object fabrica { method sumador(n) = { x => n + x } }
      const diez = fabrica.sumador(10)
      const veinte = fabrica.sumador(20)
      diez.apply(3) + veinte.apply(1)",
    "34",
  )]);
}

#[test]
fn nested_closure_forwards_a_capture_and_shares_parent_writes() {
  check(&[(
    "let n = 1\nconst make = { { n = n + 1 } }\nconst bump = make.apply()\nn = 10\nbump.apply()\nn",
    "11",
  )]);
}

#[test]
fn nested_closure_cannot_assign_to_an_outer_const() {
  let (_, result) = compile("const n = 1\nconst make = { { n = 2 } }");
  assert!(matches!(result, Err(CompileError::AssignToConst(name)) if name == "n"));
}

#[test]
fn closure_siblings_share_an_escaped_local() {
  check(&[(
    r"object contador {
        let incrementar = null
        method crear() {
          let n = 0
          incrementar = { n = n + 1 }
          return { n }
        }
        method avanzar() = incrementar.apply()
      }
      const leer = contador.crear()
      contador.avanzar()
      contador.avanzar()
      leer.apply()",
    "2",
  )]);
}

#[test]
fn equality_comes_from_object() {
  check(&[
    // an object equals itself and nothing else
    ("class Ave {}\nconst a = new Ave()\na == a", "true"),
    (
      "class Ave {}\nconst a = new Ave()\nconst b = new Ave()\na == b",
      "false",
    ),
    (
      "class Ave {}\nconst a = new Ave()\nconst b = new Ave()\na != b",
      "true",
    ),
    // `!=` asks `==`, so a user `==` also decides `!=`
    (
      "class Siempre { override method ==(other) = true }\nnew Siempre() == 5",
      "true",
    ),
    (
      "class Siempre { override method ==(other) = true }\nnew Siempre() != new Siempre()",
      "false",
    ),
    // a primitive never equals an object
    ("class Ave {}\n5 == new Ave()", "false"),
  ]);
}

#[test]
fn a_string_is_its_own_to_string() {
  check(&[("\"hola\".toString()", "\"hola\"")]);
}

#[test]
fn subclasses_see_inherited_fields() {
  check(&[
    // every class is declared before its parent, two levels deep
    (
      "class C inherits B { method f() { x = 5\nreturn x } }
      class B inherits A {}
      class A { let x = 1 }
      new C().f()",
      "5",
    ),
    // inherited and own fields get different slots
    (
      "class A { let x = 0 }
      class B inherits A {
        let y = 0
        method f() { x = 1\ny = 2\nreturn x * 10 + y }
      }
      new B().f()",
      "12",
    ),
    // the parent's initializers run too
    (
      "class A { let x = 1 }
      class B inherits A {
        let y = 2
        method f() { return x * 10 + y }
      }
      new B().f()",
      "12",
    ),
  ]);
}

#[test]
fn invalid_hierarchies_are_compile_errors() {
  assert_eq!(
    compile("class A inherits B {} class B inherits A {}")
      .1
      .err(),
    Some(CompileError::Unsupported(
      "cyclic class hierarchy".to_string()
    )),
  );
  assert_eq!(
    compile("class A inherits Nope {}").1.err(),
    Some(CompileError::UndefinedName("Nope".to_string())),
  );
  assert!(matches!(
    compile("class A {} class B {} class C inherits A, B {}").1,
    Err(CompileError::Unsupported(_))
  ));
}

#[test]
fn subclasses_run_parent_initializers() {
  check(&[(
    "class A { property x = 1 }
    class B inherits A { property y = 2 }
    const b = new B()
    b.x() * 10 + b.y()",
    "12",
  )]);
}

#[test]
fn new_runs_initialize_after_the_defaults() {
  check(&[
    // initialize sees the field default, and mutates it
    (
      "class A {
        let x = 1
        method initialize() { x = x + 1 }
        method f() = x
      }
      new A().f()",
      "2",
    ),
    // each instance is initialized on its own
    (
      "class A {
        let x = 1
        method initialize() { x = x + 1 }
        method f() = x
      }
      const a = new A()
      const b = new A()
      a.f() * 10 + b.f()",
      "22",
    ),
    // what initialize returns is dropped: `new` still gives the object
    (
      "class A { method initialize() = 5\nmethod f() = 1 }
      new A().f()",
      "1",
    ),
  ]);
}

#[test]
fn initialize_is_inherited_and_can_be_overridden() {
  check(&[
    (
      "class A {
        let x = 0
        method initialize() { x = 7 }
        method f() = x
      }
      class B inherits A {}
      new B().f()",
      "7",
    ),
    (
      "class A {
        let x = 0
        method initialize() { x = 7 }
        method f() = x
      }
      class B inherits A { override method initialize() { x = 9 } }
      new A().f() * 10 + new B().f()",
      "79",
    ),
  ]);
}

#[test]
fn objects_run_initialize_when_created() {
  check(&[
    (
      "object o {
        let x = 0
        method initialize() { x = 3 }
        method f() = x
      }
      o.f()",
      "3",
    ),
    // an object without initialize is untouched
    ("object o { method f() = 4 }\no.f()", "4"),
  ]);
}

#[test]
fn an_object_initialize_takes_no_arguments() {
  assert_eq!(
    compile("object o { method initialize(x) {} }\n1").1.err(),
    Some(CompileError::ObjectInitializeParams("o".to_string())),
  );
}

#[test]
fn new_passes_its_arguments_to_initialize() {
  check(&[
    // the defaults run first, then initialize sees the argument
    (
      "class A {
        let x = 1
        method initialize(v) { x = x + v }
        method f() = x
      }
      new A(5).f()",
      "6",
    ),
    // arguments keep their positions
    (
      "class A {
        let x = 0
        method initialize(a, b) { x = a * 10 + b }
        method f() = x
      }
      new A(1, 2).f()",
      "12",
    ),
    // an argument can itself be a `new`, and the stack stays balanced
    (
      "class A {
        let x = 0
        method initialize(v) { x = v }
        method f() = x
      }
      class B {
        let a = null
        method initialize(other) { a = other }
        method f() = a.f()
      }
      new B(new A(8)).f() + 1",
      "9",
    ),
    // inherited initialize takes arguments too
    (
      "class A {
        let x = 0
        method initialize(v) { x = v }
        method f() = x
      }
      class B inherits A {}
      new B(4).f()",
      "4",
    ),
  ]);
}

#[test]
fn new_checks_the_arguments_against_initialize() {
  let arity = |class: &str, expected: u8, got: usize| {
    Some(CompileError::InitializeArity {
      class: class.to_string(),
      expected,
      got,
    })
  };
  // no initialize at all, but arguments
  assert_eq!(compile("class A {}\nnew A(1)").1.err(), arity("A", 0, 1));
  // initialize(x) called without arguments
  assert_eq!(
    compile("class A { method initialize(x) {} }\nnew A()")
      .1
      .err(),
    arity("A", 1, 0)
  );
  // too many
  assert_eq!(
    compile("class A { method initialize(x) {} }\nnew A(1, 2)")
      .1
      .err(),
    arity("A", 1, 2)
  );
  // the child's own initialize shadows the parent's, arity included
  assert_eq!(
    compile(
      "class A { method initialize(x) {} }
      class B inherits A { method initialize(a, b) {} }
      new B(1)"
    )
    .1
    .err(),
    arity("B", 2, 1)
  );
}

#[test]
fn class_can_call_a_mixin_method() {
  check(&[(
    "mixin Volador { method volar() = 42 }
     class Ave with Volador {}
     new Ave().volar()",
    "42",
  )]);
}

#[test]
fn unknown_mixin_is_a_compile_error() {
  assert_eq!(
    compile("class Ave with Inexistente {}").1.err(),
    Some(CompileError::UndefinedName("Inexistente".to_string())),
  );
}

#[test]
fn subclasses_inherit_and_override_methods() {
  check(&[(
    "class A { method f() = 1\nmethod g() = 2 }
    class B inherits A { override method g() = 3 }
    new B().f() * 10 + new B().g()",
    "13",
  )]);
}

#[test]
fn overrides_do_not_leak_to_parents_or_siblings() {
  check(&[(
    "class A { method f() = 1 }
    class B inherits A { override method f() = 2 }
    class C inherits A {}
    new A().f() * 100 + new B().f() * 10 + new C().f()",
    "121",
  )]);
}

#[test]
fn inherited_methods_dispatch_on_the_receiver() {
  // `twice` lives in A, but its self send must reach B's override, even from C
  check(&[(
    "class C inherits B {}
    class B inherits A { override method digit() = 2 }
    class A {
      method digit() = 1
      method twice() = self.digit() * 11
    }
    new A().twice() * 100 + new C().twice()",
    "1122",
  )]);
}

#[test]
fn a_method_overrides_an_inherited_property() {
  check(&[(
    "class A { property x = 1 }
    class B inherits A { override method x() = 2 }
    new B().x()",
    "2",
  )]);
}

#[test]
#[should_panic(expected = "B does not understand #x=")]
fn an_inherited_const_property_has_no_setter() {
  eval(
    "class A { const property x = 7 }
    class B inherits A {}
    const b = new B()
    b.x = 2",
  );
}

// Known bugs. Remove the `ignore` together with the fix.

#[test]
fn strings_and_booleans_compare_by_value() {
  check(&[("\"a\" == \"a\"", "true"), ("true == false", "false")]);
}

#[test]
fn identifiers_may_start_like_a_literal() {
  check(&[
    ("const trueValue = 1\ntrueValue", "1"),
    ("const falsey = 2\nfalsey", "2"),
    ("const nullable = 3\nnullable", "3"),
  ]);
}

#[test]
fn else_may_start_on_the_next_line() {
  check(&[("if (false) { 1 }\nelse { 2 }", "2")]);
}

#[test]
#[ignore = "bug: every send recurses on the Rust stack, deep recursion overflows"]
fn deep_recursion_does_not_overflow() {
  check(&[(
    "object o { method f(n) = if (n == 0) 0 else 1 + self.f(n - 1) } o.f(100000)",
    "100000",
  )]);
}

#[test]
fn reassigning_a_const_is_a_compile_error() {
  assert!(compile("const a = 1\na = 2").1.is_err());
}

#[test]
fn reassigning_a_const_field_is_a_compile_error() {
  let src = "class A { const property x = 1 }
    class B inherits A { method f() { x = 2 } }";
  assert!(compile(src).1.is_err());
}

#[test]
fn class_name_is_the_receivers_own_class() {
  check(&[
    ("class Ave {}\nnew Ave().className()", "\"Ave\""),
    ("5.className()", "\"Number\""),
    ("true.className()", "\"Boolean\""),
    ("\"a\".className()", "\"String\""),
    // inherited from Object through a parent, still the child's name
    (
      "class Ave {}\nclass Loro inherits Ave {}\nnew Loro().className()",
      "\"Loro\"",
    ),
  ]);
}

#[test]
fn new_with_named_arguments_assigns_fields() {
  check(&[
    // a given field replaces its default, the others keep theirs
    (
      "class P {
        let x = 1
        let y = 2
        method s() = x * 10 + y
      }
      new P(x = 5).s()",
      "52",
    ),
    // order in the `new` doesn't matter
    (
      "class P {
        let x = 1
        let y = 2
        method s() = x * 10 + y
      }
      new P(y = 3, x = 4).s()",
      "43",
    ),
    // a const can be given in the `new`
    ("class P { const property x = 1 }\nnew P(x = 7).x()", "7"),
    // an inherited field can be given too
    (
      "class A { let x = 1 }
      class B inherits A {
        let y = 2
        method s() = x * 10 + y
      }
      new B(x = 5).s()",
      "52",
    ),
    // `x = null` counts as given
    ("class P { property x = 1 }\nnew P(x = null).x()", "null"),
    // a default can read a field that was given
    (
      "class P {
        let x = 1
        let d = x * 2
        method d() = d
      }
      new P(x = 5).d()",
      "10",
    ),
    // the default of a given field is never evaluated
    (
      "object c {
        let n = 0
        method hit() {
          n = n + 1
          return n
        }
        method n() = n
      }
      class P { let x = c.hit() }
      const a = new P(x = 5)
      const b = new P()
      c.n()",
      "1",
    ),
    // initialize runs after the given fields are set
    (
      "class Q {
        let z = 5
        method initialize() { z = z + 1 }
        method z() = z
      }
      new Q(z = 7).z()",
      "8",
    ),
  ]);
}

#[test]
fn new_with_named_arguments_is_checked() {
  let unknown = |class: &str, field: &str| {
    Some(CompileError::UnknownField {
      class: class.to_string(),
      field: field.to_string(),
    })
  };
  assert_eq!(
    compile("class P { let x = 1 }\nnew P(z = 1)").1.err(),
    unknown("P", "z")
  );
  // a class without fields has nothing to name
  assert_eq!(
    compile("class A {}\nnew A(x = 1)").1.err(),
    unknown("A", "x")
  );
  // the same field twice
  assert_eq!(
    compile("class P { let x = 1 }\nnew P(x = 1, x = 2)")
      .1
      .err(),
    Some(CompileError::DuplicateField("x".to_string()))
  );
  // named arguments are not parameters of initialize, so it can't take any
  assert_eq!(
    compile("class A { let y = 1\nmethod initialize(x) {} }\nnew A(y = 1)")
      .1
      .err(),
    Some(CompileError::InitializeArity {
      class: "A".to_string(),
      expected: 1,
      got: 0,
    })
  );
  // positional first, then a name: not a valid mix
  assert_eq!(
    compile("class P { let y = 1 }\nnew P(1, y = 2)").1.err(),
    Some(CompileError::MixedArgs("P".to_string()))
  );
}

fn fields(prefix: &str, count: usize) -> String {
  (0..count).fold(String::new(), |mut acc, i| {
    let _ = writeln!(acc, "property {prefix}{i} = 0");
    acc
  })
}

#[test]
fn a_class_may_have_up_to_63_fields() {
  // the last field is bit 62 of the mask
  let src = format!(
    "class A {{\n{}}}\nconst a = new A(a62 = 7)\na.a62() * 10 + a.a0()",
    fields("a", 63)
  );
  assert_eq!(eval(&src), "70");
}

#[test]
fn more_than_63_fields_is_a_compile_error() {
  let too_many = |class: &str| {
    Some(CompileError::Unsupported(format!(
      "more than 63 fields in {class}"
    )))
  };

  // the class is rejected even if nobody instantiates it
  let src = format!("class A {{\n{}}}\n1", fields("a", 64));
  assert_eq!(compile(&src).1.err(), too_many("A"));

  // inherited fields count: 40 + 24
  let src = format!(
    "class A {{\n{}}}\nclass B inherits A {{\n{}}}\n1",
    fields("a", 40),
    fields("b", 24)
  );
  assert_eq!(compile(&src).1.err(), too_many("B"));

  // and so does a singleton
  let src = format!("object o {{\n{}}}\n1", fields("a", 64));
  assert_eq!(compile(&src).1.err(), too_many("o"));
}

#[test]
fn super_calls_the_parent_version_of_the_method() {
  check(&[
    // un nivel, sin args
    (
      "class A { method f() = 1 }
      class B inherits A { override method f() = super() + 10 }
      new B().f()",
      "11",
    ),
    // con args
    (
      "class A { method f(x) = x * 2 }
      class B inherits A { override method f(x) = super(x + 1) }
      new B().f(4)",
      "10",
    ),
    // tres niveles: resuelve contra la clase donde esta escrito, no contra el receptor
    (
      "class A { method f() = 1 }
      class B inherits A { override method f() = super() + 10 }
      class C inherits B { override method f() = super() + 100 }
      new C().f()",
      "111",
    ),
    // forma super.f()
    (
      "class A { method f() = 1 }
      class B inherits A { override method f() = super.f() + 10 }
      new B().f()",
      "11",
    ),
  ]);
}
