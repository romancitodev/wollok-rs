/// Item parsing utilities
///
/// This module contains all item-related parsing logic, including:
/// - Object declarations
/// - Method declarations and signatures
/// - Property declarations
/// - Const and let declarations
use tracing::{debug, info, trace, warn};
use wollok_lexer::{
  macros::{T, kw},
  token::{Span, Spanned, Token},
};

use crate::{
  ast::Stmt,
  expr::SpannedExpr,
  item::{
    Item, ItemClass, ItemConst, ItemImport, ItemLet, ItemMethod, ItemMixin, ItemObject,
    ItemPrefixedMethod, ItemProperty, Prefix, Signature, SpannedItem,
  },
  source::Ast,
};

impl Ast<'_> {
  fn parse_native(&mut self) -> ItemMethod {
    info!("Entering on native method");
    self.expect_token(&kw!(Method));
    ItemMethod {
      signature: self.parse_method_signature(),
      body: None,
      inline: false,
    }
  }

  fn parse_override(&mut self) -> (SpannedItem, Prefix) {
    if self.consume(&kw!(Fallible)) {
      info!("Entering on fallible method");
      (self.parse_item(), Prefix::OverrideFallible)
    } else if self.consume(&kw!(Native)) {
      info!("Entering on native method");
      let from = self.next_from();
      let method = Item::Method(self.parse_native());
      (self.spanned(from, method), Prefix::OverrideNative)
    } else {
      (self.parse_item(), Prefix::Override)
    }
  }

  pub(crate) fn parse_class_item(&mut self) -> SpannedItem {
    self.skip_comments();
    let from = self.next_from();
    let node = self.parse_class_item_node();
    self.spanned(from, node)
  }

  fn parse_class_item_node(&mut self) -> Item {
    if self.consume(&kw!(Override)) {
      info!("Entering on override item");
      let (item, prefix) = self.parse_override();
      let Item::Method(method) = item.node else {
        self.error_in_place("expected a method");
      };
      Item::PrefixedMethod(ItemPrefixedMethod { prefix, method })
    } else if self.consume(&kw!(Fallible)) {
      let Item::Method(method) = self.parse_item().node else {
        self.error_in_place("expected a method");
      };
      Item::PrefixedMethod(ItemPrefixedMethod {
        prefix: Prefix::Fallible,
        method,
      })
    } else if self.consume(&kw!(Abstract)) {
      info!("Entering on abstract method");
      self.expect_token(&kw!(Method));
      let signature = self.parse_method_signature();
      Item::PrefixedMethod(ItemPrefixedMethod {
        prefix: Prefix::Abstract,
        method: ItemMethod {
          signature,
          body: None,
          inline: false,
        },
      })
    } else if self.consume(&kw!(Native)) {
      info!("Entering on native method");
      Item::PrefixedMethod(ItemPrefixedMethod {
        prefix: Prefix::Native,
        method: self.parse_native(),
      })
    } else {
      self.parse_item().node
    }
  }

  /// Parses items (const, let, property, method declarations)
  pub(crate) fn parse_item(&mut self) -> SpannedItem {
    self.skip_comments();
    let from = self.next_from();
    let node = self.parse_item_node();
    self.spanned(from, node)
  }

  fn parse_item_node(&mut self) -> Item {
    let item = self.expect();
    debug!("Parsing item: {:?}", *item);
    match *item {
      kw!(Const) => {
        trace!("Parsing const declaration");
        if self.consume(&kw!(Property)) {
          let name = self.expect_ident("Expected object identifier"); // Here we should expect the object ident.
          self.expect_token(&T!(Equals));
          let expr = Box::new(self.parse_expr());
          debug!("Parsed const property '{}' with expression", name);
          return Item::Property(ItemProperty {
            name,
            expr,
            readonly: true,
          });
        }
        let name = self.expect_ident("Expected object identifier"); // Here we should expect the object ident.
        self.expect_token(&T!(Equals));
        let expr = Box::new(self.parse_expr());
        debug!("Parsed const '{}' with expression", name);
        Item::Const(ItemConst { name, expr })
      }
      kw!(Let) => {
        trace!("Parsing let declaration");
        let name = self.expect_ident("Expected object identifier"); // Here we should expect the object ident.
        self.expect_token(&T!(Equals));
        let expr = Box::new(self.parse_expr());
        debug!("Parsed let '{}' with expression", name);
        Item::Let(ItemLet { name, expr })
      }
      kw!(Property) => {
        trace!("Parsing property declaration");
        let name = self.expect_ident("Expected object identifier"); // Here we should expect the object ident.
        self.expect_token(&T!(Equals));
        let expr = Box::new(self.parse_expr());
        debug!("Parsed property '{}' with expression", name);
        Item::Property(ItemProperty {
          name,
          expr,
          readonly: false,
        })
      }
      kw!(Method) => {
        trace!("Parsing method declaration");
        let signature = self.parse_method_signature();

        if self.consume(&T!(OpenBrace)) {
          let body = self.parse_block();
          self.expect_token(&T!(CloseBrace));
          Item::Method(ItemMethod {
            signature,
            body: Some(body),
            inline: false,
          })
        } else if self.consume(&T!(Equals)) {
          let body = self.parse_inline_block();
          Item::Method(ItemMethod {
            signature,
            body: Some(body),
            inline: true,
          })
        } else {
          self.error_in_place("Expected '{' or '=' after method signature");
        }
      }
      _ => {
        warn!("Unexpected token in item parsing: {:?}", *item);
        self.error_in_place(format!("Unexpected token in item parsing: {:?}", *item))
      }
    }
  }

  /// Parses method signature including name and parameters
  pub(crate) fn parse_method_signature(&mut self) -> Signature {
    let name = if let Some((op, _, _)) = self.peek_operator() {
      self.advance(); // We force the operator to be consumed
      op.as_str().to_owned()
    } else {
      self.expect_ident("Expected method identifier")
    };

    self.expect_token(&T!(OpenParen));
    let params = self.parse_identifier_list(&T!(CloseParen));

    trace!(
      "Parsed method signature: {}({})",
      name,
      params
        .iter()
        .map(|p| p.name.as_str())
        .collect::<Vec<&str>>()
        .join(", ")
    );

    Signature {
      ident: name,
      params,
    }
  }

  pub(crate) fn parse_params(&mut self) -> Vec<SpannedExpr> {
    self.expect_token(&T!(OpenParen));
    let params = self.parse_separated_list(Ast::parse_expr, &T!(Comma), &T!(CloseParen));
    trace!("Parsed {} parameters", params.len());
    params
  }

  pub(crate) fn parse_import(&mut self, from: usize) -> Stmt {
    let mut module = self.expect_ident("Expected module name");
    let mut wildcard = false;

    while self.consume(&T!(Dot)) {
      if self.consume(&T!(Multiply)) {
        wildcard = true;
        break;
      }
      let part = self.expect_ident("Expected module path segment");
      module.push('.');
      module.push_str(&part);
    }

    Stmt::Item(self.spanned(from, Item::Import(ItemImport { module, wildcard })))
  }

  /// Parses `keyword name, name, ...`, e.g. `inherits A, B` or
  /// `with M, N`. Returns `None` if `keyword` isn't there at all.
  fn parse_name_list_after(&mut self, keyword: &Token) -> Option<Vec<String>> {
    if !self.consume(keyword) {
      return None;
    }
    let mut names = vec![self.expect_ident("Expected identifier")];
    while self.consume(&T!(Comma)) {
      if self.check(&T!(OpenBrace)) {
        let (span, _) = self.advance().unwrap().split();
        self.error_at(span, "Expected identifer, got , instead");
      }
      names.push(self.expect_ident("Expected identifier"));
    }
    Some(names)
  }

  /// Parses a class declaration with its body
  pub(crate) fn parse_class(&mut self, from: usize, is_abstract: bool) -> Stmt {
    trace!("Starting class parsing");
    let name = self.expect_ident("Expected class identifier"); // Here we should expect the object ident.
    debug!("Parsing class '{}'", name);
    let superclass = self.parse_name_list_after(&kw!(Inherits));
    let mixins = self.parse_name_list_after(&kw!(With));
    self.expect_token(&T!(OpenBrace)); // Here we should expect the `{`
    self.skip_trivia();
    let body = self.parse_class_body();
    self.expect_token(&T!(CloseBrace)); // Here we should expect the `}`
    let end = self.last_token_end();
    self.skip_trivia();
    info!(
      "Successfully parsed class '{}' with {} items",
      name,
      body.len()
    );

    Stmt::Item(Spanned::new(
      Item::Class(ItemClass {
        name,
        superclass,
        mixins,
        body,
        is_abstract,
      }),
      Span { from, to: end },
    ))
  }

  /// Parses an object declaration with its body
  pub(crate) fn parse_object(&mut self, from: usize) -> Stmt {
    trace!("Starting object parsing");
    let name = self.expect_ident("Expected object identifier"); // Here we should expect the object ident.
    debug!("Parsing object '{}'", name);
    self.expect_token(&T!(OpenBrace)); // Here we should expect the `{`
    self.skip_trivia();
    let body = self.parse_object_body();
    self.expect_token(&T!(CloseBrace)); // Here we should expect the `}`
    let end = self.last_token_end();
    self.skip_trivia();
    info!(
      "Successfully parsed object '{}' with {} items",
      name,
      body.len()
    );

    Stmt::Item(Spanned::new(
      Item::Object(ItemObject { name, body }),
      Span { from, to: end },
    ))
  }

  /// Parses a mixin declaration with its body (methods, including
  /// abstract ones — a mixin body parses like a class body).
  pub(crate) fn parse_mixin(&mut self, from: usize) -> Stmt {
    trace!("Starting mixin parsing");
    let name = self.expect_ident("Expected mixin identifier");
    self.expect_token(&T!(OpenBrace));
    self.skip_trivia();
    let body = self.parse_class_body();
    self.expect_token(&T!(CloseBrace));
    let end = self.last_token_end();
    self.skip_trivia();
    info!(
      "Successfully parsed mixin '{}' with {} items",
      name,
      body.len()
    );

    Stmt::Item(Spanned::new(
      Item::Mixin(ItemMixin { name, body }),
      Span { from, to: end },
    ))
  }

  /// Parses the body of an object (its properties, methods, etc.)
  pub(crate) fn parse_object_body(&mut self) -> Vec<SpannedItem> {
    let mut body = Vec::new();

    loop {
      self.skip_trivia();

      // Check for end of object
      if self.check(&T!(CloseBrace)) {
        break;
      }

      // Parse item
      let stmt = self.parse_class_item();
      Self::push_to_node(stmt, &mut body);
    }

    body
  }

  /// Parses the body of a class (very similar to `parse_object_body`) (its properties, methods, etc.)
  pub(crate) fn parse_class_body(&mut self) -> Vec<SpannedItem> {
    let mut body = Vec::new();

    loop {
      self.skip_trivia();

      // Check for end of object
      if self.check(&T!(CloseBrace)) {
        break;
      }

      // Parse item
      let stmt = self.parse_class_item();
      Self::push_to_node(stmt, &mut body);
    }

    body
  }
}
