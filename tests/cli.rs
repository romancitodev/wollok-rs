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
