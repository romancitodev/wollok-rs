use std::assert_matches;
use std::fs;
use std::process::Command;

#[test]
fn lexical_error_exits_with_failure() {
  let file = concat!(env!("CARGO_TARGET_TMPDIR"), "/error.wlk");
  fs::write(file, "@").unwrap(); // never fails.

  let status = Command::new(env!("CARGO_BIN_EXE_wollok_rs"))
    .arg(file)
    .status()
    .unwrap();

  assert_matches!(status.code(), Some(1));
}

#[test]
fn lexical_error_part_two() {
  let file = concat!(env!("CARGO_TARGET_TMPDIR"), "/nope.wlk");
  fs::write(file, "nope").unwrap(); // never fails.

  let status = Command::new(env!("CARGO_BIN_EXE_wollok_rs"))
    .arg(file)
    .status()
    .unwrap();

  assert_matches!(status.code(), Some(1));
}

#[test]
fn float_numbers_with_methods() {
  let file = concat!(env!("CARGO_TARGET_TMPDIR"), "/float.wlk");
  fs::write(file, "5.toString()\n5.5").unwrap(); // never fails.

  let status = Command::new(env!("CARGO_BIN_EXE_wollok_rs"))
    .arg(file)
    .status()
    .unwrap();

  assert_matches!(status.code(), Some(0));
}
