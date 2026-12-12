use std::fs;
use std::process::{Command, Output};

/// Runs the binary on `source`. `name` must be unique, tests run in parallel.
fn run(name: &str, source: &str) -> Output {
  let file = format!("{}/{name}.wlk", env!("CARGO_TARGET_TMPDIR"));
  fs::write(&file, source).unwrap();
  Command::new(env!("CARGO_BIN_EXE_wollok_rs"))
    .arg(file)
    .env_remove("RUST_LOG") // logs share stdout with the program
    .output()
    .unwrap()
}

fn stdout(output: &Output) -> Vec<&str> {
  std::str::from_utf8(&output.stdout)
    .unwrap()
    .lines()
    .collect()
}

#[test]
fn println_writes_one_line_per_call_with_any_number_of_arguments() {
  let output = run(
    "println",
    r#"class Ave { override method toString() = "pio" }
console.println("hola")
console.println()
console.println(1, " ", true, " ", new Ave(), [new Ave()])"#,
  );

  assert!(output.status.success());
  assert_eq!(stdout(&output), ["hola", "", "1 true pio[pio]", "=> Null"]);
}

#[test]
fn overriding_without_override_is_rejected() {
  let output = run(
    "must_override",
    r#"class Ave { method toString() = "pio" }"#,
  );

  assert_eq!(output.status.code(), Some(1));
  assert!(String::from_utf8_lossy(&output.stderr).contains("must override: toString"));
}

#[test]
fn the_last_value_is_printed() {
  let output = run("result", r#""wol" + "lok""#);

  assert!(output.status.success());
  assert_eq!(stdout(&output), [r#"=> "wollok""#]);
}

#[test]
fn lexical_error_exits_with_failure() {
  let output = run("lexical_error", "@");

  assert_eq!(output.status.code(), Some(1));
  assert_eq!(stdout(&output), Vec::<&str>::new());
}

#[test]
fn compile_error_is_reported_and_nothing_runs() {
  let output = run("compile_error", "console.println(\"no\")\nnope");

  assert_eq!(output.status.code(), Some(1));
  assert_eq!(stdout(&output), Vec::<&str>::new());
  assert!(String::from_utf8_lossy(&output.stderr).contains("nope"));
}

/// Only checks what must hold however errors end up being reported: the
/// program ran up to the failing line, failed, and named the culprit.
#[test]
fn runtime_errors_fail_and_name_what_went_wrong() {
  let cases: [(&str, &str, &[&str]); 8] = [
    ("number", "5.fly()", &["Number", "fly"]),
    ("boolean", "true.fly()", &["Boolean", "fly"]),
    ("null", "null.fly()", &["Null", "fly"]),
    ("object", "class Ave {} new Ave().fly()", &["Ave", "fly"]),
    ("arity", "object o { method fly(a) = a } o.fly()", &["fly"]),
    (
      "readonly",
      "class P { const property x = 1 } const p = new P() p.x = 2",
      &["x="],
    ),
    ("condition", "if (1) 2", &[]),
    ("division", "1 / 0", &[]),
  ];

  for (name, failing, mentions) in cases {
    let output = run(
      &format!("runtime_{name}"),
      &format!("console.println(\"before\")\n{failing}"),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "{failing} should fail");
    assert_eq!(stdout(&output), ["before"], "{failing}: {stderr}");
    for word in mentions {
      assert!(stderr.contains(word), "{failing}: no `{word}` in {stderr}");
    }
  }
}

#[test]
fn no_file_or_a_missing_file_fails_without_output() {
  let missing = format!("{}/does_not_exist.wlk", env!("CARGO_TARGET_TMPDIR"));

  for args in [vec![], vec![missing]] {
    let output = Command::new(env!("CARGO_BIN_EXE_wollok_rs"))
      .args(&args)
      .env_remove("RUST_LOG")
      .output()
      .unwrap();

    assert!(!output.status.success(), "args: {args:?}");
    assert_eq!(stdout(&output), Vec::<&str>::new(), "args: {args:?}");
  }
}
