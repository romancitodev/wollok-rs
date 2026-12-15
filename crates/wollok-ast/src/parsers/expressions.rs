/// Expression parsing utilities
///
/// This module contains all expression-related parsing logic, including:
/// - Primary expressions (literals, identifiers, parentheses)
/// - Assignment expressions
/// - Field access expressions
use tracing::{debug, trace};
use wollok_common::ast::{BinaryOp, UnaryOp};
use wollok_lexer::{
  macros::{T, kw},
  token::{Literal, Span, Spanned, Token},
};

use crate::{
  ast::Stmt,
  expr::{
    Block, Expr, ExprAssign, ExprBinary, ExprCall, ExprCatch, ExprClosure, ExprField, ExprIf,
    ExprLit, ExprReturn, ExprTry, ExprTryBlock, ExprUnary, NewArgs, SpannedExpr,
  },
  source::{Ast, string_text, token_text},
};

impl Ast<'_> {
  /// Parses a complete expression, handling assignments and primary expressions
  pub(crate) fn parse_expr(&mut self) -> SpannedExpr {
    self.parse_assignment_expr()
  }

  pub(crate) fn parse_new_args(&mut self) -> NewArgs {
    self.expect_token(&T!(OpenParen));
    self.skip_trivia();

    let named = self.peek_token() == Some(&Token::Ident) && self.peek_nth(1) == Some(&T!(Equals));

    if named {
      NewArgs::Named(self.parse_separated_list(
        |p| {
          let name = p.expect_ident("expected named argument name");
          p.expect_token(&T!(Equals));
          let value = p.parse_expr();
          (name, value)
        },
        &T!(Comma),
        &T!(CloseParen),
      ))
    } else {
      NewArgs::Positional(self.parse_separated_list(Ast::parse_expr, &T!(Comma), &T!(CloseParen)))
    }
  }

  /// Parses assignment expressions (e.g., `variable = value`)
  pub(crate) fn parse_assignment_expr(&mut self) -> SpannedExpr {
    let expr = self.parse_primary_expr();

    // Check if this is an assignment
    if self.consume(&T!(Equals)) {
      let value = Box::new(self.parse_expr());
      // Create assignment expression
      let from = expr.span.from;
      return self.spanned(
        from,
        Expr::Assign(ExprAssign {
          left: Box::new(expr),
          right: value,
        }),
      );
    }

    expr
  }

  /// Parses primary expressions (literals, identifiers, collections, etc.)
  pub(crate) fn parse_primary_expr(&mut self) -> SpannedExpr {
    let expr = self.parse_unary_expr();
    self.parse_binary_expr(expr, 0)
  }

  pub(crate) fn parse_unary_expr(&mut self) -> SpannedExpr {
    let from = self.next_from();
    if self.consume(&T!(Minus)) {
      let operand = self.parse_unary_expr();
      let node = match operand.node {
        Expr::Lit(ExprLit {
          value: Literal::Integer(n),
        }) => Expr::Lit(ExprLit {
          value: Literal::Integer(-n),
        }),
        Expr::Lit(ExprLit {
          value: Literal::Float(f),
        }) => Expr::Lit(ExprLit {
          value: Literal::Float(-f),
        }),
        node => Expr::Binary(ExprBinary {
          left: Box::new(Spanned::new(
            Expr::Lit(ExprLit {
              value: Literal::Integer(0),
            }),
            Span::char(from),
          )),
          right: Box::new(Spanned::new(node, operand.span)),
          op: BinaryOp::Minus,
        }),
      };
      return self.spanned(from, node);
    }
    if self.consume(&T!(Bang)) {
      let operand = Box::new(self.parse_unary_expr());
      return self.spanned(
        from,
        Expr::Unary(ExprUnary {
          op: UnaryOp::Not,
          expr: operand,
        }),
      );
    }
    self.parse_postfix_expr()
  }

  /// Parses postfix expressions (function calls, field access, etc.)
  /// Only allows calls on callable expressions (identifiers, field access, parentheses)
  pub(crate) fn parse_postfix_expr(&mut self) -> SpannedExpr {
    let mut expr = self.parse_atomic_expr();

    loop {
      if self.next_significant_is(&T!(Dot)) {
        self.skip_trivia();
      }
      if self.check(&T!(OpenParen)) && Self::is_callable(&expr) {
        // Function call: expr() - but only if expr is callable
        let args = self.parse_params();
        let from = expr.span.from;
        expr = self.spanned(
          from,
          Expr::Call(ExprCall {
            callee: Box::new(expr),
            args,
          }),
        );
      } else if self.check(&T!(Dot)) {
        // Field access: expr.field
        self.advance(); // consume the dot
        let field_name = self.expect_ident("Expected field name");
        let from = expr.span.from;
        expr = self.spanned(
          from,
          Expr::Field(ExprField {
            name: field_name,
            base: Box::new(expr),
          }),
        );
      } else {
        // No more postfix operations
        break;
      }
    }

    expr
  }

  /// Determines if an expression can be called (i.e., can have () after it)
  fn is_callable(expr: &SpannedExpr) -> bool {
    matches!(
      expr.node,
      // Identifiers can be called: foo()
      Expr::Field(_) |
            // Method calls can be chained: obj.method1().method2()
            Expr::Call(_) |
            // Object instantiation can be called: new Foo().method()
            Expr::Class(_) |
            Expr::Self_ |
            Expr::Super_
    )
  }

  /// Parses atomic expressions without binary operations
  pub(crate) fn parse_atomic_expr(&mut self) -> SpannedExpr {
    let token = self.expect();
    let from = token.span.from;
    let leaf = Span {
      from,
      to: token.span.to,
    };
    trace!("Parsing atomic expression with token: {:?}", *token);
    self.skip_comments();

    match *token {
      Token::Ident => {
        let ident = token_text(self.base, &token).to_owned();
        if self.consume(&T!(FatArrow)) {
          let body = self.parse_expr_or_block();
          self.spanned(
            from,
            Expr::Closure(ExprClosure {
              params: vec![ident],
              body,
            }),
          )
        } else {
          Spanned::new(
            Expr::Field(ExprField {
              name: ident,
              base: Box::new(Spanned::new(Expr::Self_, leaf)),
            }),
            leaf,
          )
        }
      }
      kw!(New) => {
        let name = self.expect_ident("Expected class name");
        let params = self.parse_new_args();
        self.spanned(from, Expr::Class(crate::expr::ExprClass { name, params }))
      }
      kw!(This) => Spanned::new(Expr::Self_, leaf),
      kw!(Super) => Spanned::new(Expr::Super_, leaf),
      kw!(If) => self.parse_if_expr(from),
      kw!(Try) => {
        if self.consume(&T!(OpenBrace)) {
          let block = self.parse_block();
          self.expect_token(&T!(CloseBrace));
          let catch = self.consume(&kw!(Catch)).then(|| {
            let param = self.expect_ident("Expected catch parameter");
            self.expect_token(&T!(OpenBrace));
            let block = self.parse_block();
            self.expect_token(&T!(CloseBrace));
            ExprCatch { param, block }
          });
          self.spanned(from, Expr::TryBlock(ExprTryBlock { block, catch }))
        } else {
          let expr = Box::new(self.parse_expr());
          self.spanned(from, Expr::Try(ExprTry { expr }))
        }
      }
      kw!(Return) => {
        let value = (!self.check(&T!(Newline)) && !self.check(&T!(CloseBrace)))
          .then(|| Box::new(self.parse_expr()));
        self.spanned(from, Expr::Return(ExprReturn { value }))
      }
      Token::Str => Spanned::new(
        Expr::Lit(ExprLit {
          value: Literal::String(string_text(self.base, &token).to_owned()),
        }),
        leaf,
      ),
      Token::Literal(ref lit) => Spanned::new(Expr::Lit(ExprLit { value: lit.clone() }), leaf),
      T!(OpenSquareBracket) => self.parse_array(from),
      T!(Hash) => self.parse_set(from),
      T!(OpenParen) => match self.optional(Self::try_parse_closure_signature) {
        Some(params) => {
          let body = self.parse_expr_or_block();
          self.spanned(from, Expr::Closure(ExprClosure { params, body }))
        }
        None => self.parse_parenthesized_expr(from),
      },
      T!(OpenBrace) => self.parse_brace_closure(from),
      _ => self.error_in_place("Expected expression"),
    }
  }

  /// Parse binary expressions using precedence climbing
  pub(crate) fn parse_binary_expr(&mut self, mut lhs: SpannedExpr, min_prec: u8) -> SpannedExpr {
    while let Some((op, prec, right_assoc)) = self.peek_operator() {
      if prec < min_prec {
        break;
      }

      self.advance(); // consume operator
      let next_prec = if right_assoc { prec } else { prec + 1 };
      let rhs_atomic = self.parse_unary_expr();
      let rhs = self.parse_binary_expr(rhs_atomic, next_prec);

      let from = lhs.span.from;
      lhs = self.spanned(
        from,
        Expr::Binary(ExprBinary {
          left: Box::new(lhs),
          right: Box::new(rhs),
          op,
        }),
      );
    }
    lhs
  }

  /// Peek at the next operator, returning (`BinaryOp`, precedence)
  pub(crate) fn peek_operator(&mut self) -> Option<(BinaryOp, u8, bool)> {
    self.peek().and_then(|peeked| {
      let token = &peeked.token.token;
      let result = match token {
        T!(Pow) => Some((BinaryOp::Pow, 6, true)),
        T!(Multiply) => Some((BinaryOp::Multiply, 5, false)),
        T!(Div) => Some((BinaryOp::Div, 5, false)),
        T!(Modulo) => Some((BinaryOp::Modulo, 5, false)),
        T!(Plus) => Some((BinaryOp::Plus, 4, false)),
        T!(Minus) => Some((BinaryOp::Minus, 4, false)),
        T!(Lt) => Some((BinaryOp::Lt, 3, false)),
        T!(Le) => Some((BinaryOp::Le, 3, false)),
        T!(Gt) => Some((BinaryOp::Gt, 3, false)),
        T!(Ge) => Some((BinaryOp::Ge, 3, false)),
        T!(Eq) => Some((BinaryOp::Eq, 2, false)),
        T!(Ne) => Some((BinaryOp::Ne, 2, false)),
        T!(And) => Some((BinaryOp::And, 1, false)),
        T!(Or) => Some((BinaryOp::Or, 0, false)),
        _ => None,
      };
      peeked.recover();
      result
    })
  }

  pub(crate) fn parse_if_expr(&mut self, from: usize) -> SpannedExpr {
    debug!("Parsing if expression");
    self.expect_token(&T!(OpenParen));
    let condition = Box::new(self.parse_expr());
    self.expect_token(&T!(CloseParen));

    let then = self.parse_expr_or_block();
    let otherwise = if self.next_significant_is(&kw!(Else)) {
      self.skip_trivia();
      self.consume(&kw!(Else));
      Some(self.parse_expr_or_block())
    } else {
      None
    };

    self.spanned(
      from,
      Expr::If(ExprIf {
        condition,
        then,
        otherwise,
      }),
    )
  }

  /// A `{ block }` or a single expression treated as a one-statement block.
  fn parse_expr_or_block(&mut self) -> Block {
    if self.consume(&T!(OpenBrace)) {
      let block = self.parse_block();
      self.expect_token(&T!(CloseBrace));
      block
    } else {
      Block {
        stmts: vec![Stmt::Expr(self.parse_expr())],
      }
    }
  }

  /// None means "not a closure signature" (e.g. `(1 + 2)`); `optional()`
  /// rolls back whatever this consumed.
  fn try_parse_closure_signature(&mut self) -> Option<Vec<String>> {
    let mut params = Vec::new();
    let base = self.base;

    match self.try_match(|t| match t.token {
      T!(CloseParen) => Some(None),
      Token::Ident => Some(Some(token_text(base, &t).to_owned())),
      _ => None,
    })? {
      None => return self.closure_signature_if_arrow_follows(params),
      Some(name) => params.push(name),
    }

    loop {
      let has_next = self.try_match(|t| match t.token {
        T!(Comma) => Some(true),
        T!(CloseParen) => Some(false),
        _ => None,
      })?;
      if has_next {
        params.push(self.try_ident()?);
      } else {
        break;
      }
    }
    self.closure_signature_if_arrow_follows(params)
  }

  fn closure_signature_if_arrow_follows(&mut self, params: Vec<String>) -> Option<Vec<String>> {
    self.try_match(|t| matches!(t.token, T!(FatArrow)).then_some(()))?;
    Some(params)
  }

  /// `{ params => body }` when a `params =>` prefix is actually there,
  /// otherwise a 0-param closure whose body is everything up to `}` —
  /// covers both `{ n => n.even() }` and a bare block like `{ 2 + 5 }`
  /// or a multi-statement `{ a = a + 1\nreturn a }`.
  fn parse_brace_closure(&mut self, from: usize) -> SpannedExpr {
    let params = self
      .optional(Self::try_parse_arrow_params)
      .unwrap_or_default();
    let body = self.parse_block();
    self.expect_token(&T!(CloseBrace));
    self.spanned(from, Expr::Closure(ExprClosure { params, body }))
  }

  fn try_parse_arrow_params(&mut self) -> Option<Vec<String>> {
    let mut params = vec![self.try_ident()?];
    loop {
      let has_next = self.try_match(|t| match t.token {
        T!(Comma) => Some(true),
        T!(FatArrow) => Some(false),
        _ => None,
      })?;
      if has_next {
        params.push(self.try_ident()?);
      } else {
        return Some(params);
      }
    }
  }

  /// Parses expressions enclosed in parentheses
  pub(crate) fn parse_parenthesized_expr(&mut self, from: usize) -> SpannedExpr {
    debug!("Parsing the parenthized expr");
    let expr = self.parse_expr();
    self.expect_token(&T!(CloseParen));
    // There is no Paren node: the inner expression keeps the parens in its span.
    self.spanned(from, expr.node)
  }

  /// Parses a single expression element (for arrays, sets, etc.)
  /// This is now unified with primary expression logic
  pub(crate) fn parse_element_expr(&mut self) -> SpannedExpr {
    self.parse_primary_expr()
  }
}
