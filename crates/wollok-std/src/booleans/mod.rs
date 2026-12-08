//! `Bool` native methods. `&&`/`||` are compiled as jumps, not `Send`
//! (see `wollok-compiler`), so they never reach here.

pub struct Boolean;

#[wollok::class("Boolean")]
impl Boolean {
  #[method]
  fn to_string(this: bool) -> String {
    this.to_string()
  }

  #[method]
  fn negate(this: bool) -> bool {
    !this
  }
}
