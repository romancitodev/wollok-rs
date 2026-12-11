use std::collections::HashMap;

use crate::bytecode::MethodNameIdx;

/// name + arity (Wollok overloads by arity: `do()` != `do(a)`)
type SelectorKey = (String, u8);

/// Interns (name, arity) so `Send` compares a `u32`, never a string.
#[derive(Debug, Default)]
pub struct SelectorTable {
  pub ids: HashMap<SelectorKey, MethodNameIdx>,
  entries: Vec<SelectorKey>,
}

impl SelectorTable {
  /// # Panics
  /// Panics if more than `u32::MAX` distinct selectors get interned.
  pub fn intern(&mut self, name: &str, arity: u8) -> MethodNameIdx {
    let key = (name.to_owned(), arity);
    if let Some(&id) = self.ids.get(&key) {
      return id;
    }
    let id =
      MethodNameIdx(u32::try_from(self.entries.len()).expect("more than u32::MAX selectors"));
    self.entries.push(key.clone());
    self.ids.insert(key, id);
    id
  }

  /// # Panics
  ///
  /// Panics if the number of entries exceeds `u32::MAX`.
  pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (MethodNameIdx, u8)> + 'a {
    self
      .entries
      .iter()
      .enumerate()
      .filter(move |(_, (n, _))| n == name)
      .map(|(i, (_, arity))| (MethodNameIdx(u32::try_from(i).unwrap()), *arity))
  }

  /// Read-only counterpart to `intern`: finds an id without creating one.
  /// Used by code that only has a `&Program` (immutable at runtime — see
  /// `docs/vm-design.md`), like `Vm::send`, to resolve a selector it
  /// didn't compile itself (e.g. calling `toString` on an arbitrary
  /// object from a native method). Only ever finds a hit if *something*
  /// in the program already interned that exact `(name, arity)` at
  /// compile time — nothing conjures a new id at runtime.
  #[must_use]
  pub fn id_of(&self, name: &str, arity: u8) -> Option<MethodNameIdx> {
    self.ids.get(&(name.to_owned(), arity)).copied()
  }

  #[must_use]
  pub fn name_of(&self, id: MethodNameIdx) -> &str {
    &self.entries[id.0 as usize].0
  }

  #[must_use]
  pub fn arity_of(&self, id: MethodNameIdx) -> u8 {
    self.entries[id.0 as usize].1
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_selector_is_identified_by_name_and_arity() {
    let mut table = SelectorTable::default();
    let id = table.intern("do", 0);

    assert_eq!(table.intern("do", 0), id);
    assert_ne!(table.intern("do", 1), id); // `do()` and `do(a)` differ
    assert_ne!(table.intern("go", 0), id);
  }
}
