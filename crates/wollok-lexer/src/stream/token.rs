use std::backtrace::Backtrace;

use crate::{
  T,
  error::{LexerErr, Result},
  token::{Keyword, Literal, Punctuation, Span, SpannedToken, Token},
};

#[derive(Default)]
pub struct LexedResult<'t> {
  pub tokens: Vec<SpannedToken>,
  pub errors: Vec<LexerErr<'t>>,
}

pub struct TokenStream<'t> {
  src: &'t str,
  pos: usize,
}

impl<'t> TokenStream<'t> {
  #[must_use]
  pub fn new(src: &'t str) -> Self {
    Self { src, pos: 0 }
  }

  #[must_use]
  pub fn lex(mut self) -> LexedResult<'t> {
    let mut out = LexedResult::default();
    loop {
      match self.next_token() {
        Ok(Some(token)) => out.tokens.push(token),
        Ok(None) => return out,
        Err(err) => out.errors.push(err),
      }
    }
  }

  fn fail(&mut self, len: usize, msg: &str) -> LexerErr<'t> {
    let span = Span {
      from: self.pos,
      to: self.pos + len,
    };
    self.pos += len;
    LexerErr {
      base: self.src,
      span,
      labels: vec![(span, msg.into())],
      backtrace: Backtrace::capture(),
    }
  }

  fn rest(&self) -> &'t str {
    &self.src[self.pos..]
  }

  fn peek(&self) -> Option<char> {
    self.rest().chars().next()
  }

  fn token(&mut self, len: usize, token: Token) -> SpannedToken {
    let from = self.pos;
    self.pos += len;
    SpannedToken::new(Span { from, to: self.pos }, token)
  }

  fn next_token(&mut self) -> Result<'t, Option<SpannedToken>> {
    while matches!(self.peek(), Some(' ' | '\r' | '\t')) {
      self.pos += 1;
    }

    let Some(c) = self.peek() else {
      return Ok(None);
    };

    let rest = self.rest();
    let token = match c {
      '\n' => self.token(1, T!(Newline)),
      // before the `/` operator
      '/' if rest.starts_with("//") => {
        let len = rest.find(['\n', '\r']).unwrap_or(rest.len());
        self.token(len, Token::Comment)
      }
      '/' if rest.starts_with("/*") => {
        let Some(end) = rest[2..].find("*/") else {
          return Err(self.fail(rest.len(), "unterminated block comment"));
        };
        self.token(end + 4, Token::Comment)
      }
      // no escapes, and a string can't cross a line
      '"' | '\'' => {
        let body = &rest[1..];
        match body.find([c, '\n']) {
          Some(end) if body[end..].starts_with(c) => self.token(end + 2, Token::Str),
          _ => {
            let len = rest.find('\n').unwrap_or(rest.len());
            return Err(self.fail(len, "unterminated string"));
          }
        }
      }
      '0'..='9' => return self.number(rest),
      c if c.is_alphanumeric() || c == '_' => {
        let len = rest
          .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
          .unwrap_or(rest.len());
        self.token(len, classify(&rest[..len]))
      }
      _ => {
        let Some((text, punct)) = PUNCTUATION.iter().find(|(text, _)| rest.starts_with(text))
        else {
          return Err(self.fail(c.len_utf8(), "unexpected character"));
        };
        self.token(text.len(), Token::Punctuation(punct.clone()))
      }
    };

    Ok(Some(token))
  }

  /// `5.foo()` is `5`, `.`, `foo`: the dot only belongs to the number when a
  /// digit follows it.
  fn number(&mut self, rest: &'t str) -> Result<'t, Option<SpannedToken>> {
    let digits = |s: &str| s.find(|ch: char| !ch.is_ascii_digit()).unwrap_or(s.len());

    let int_len = digits(rest);
    let frac_len = rest[int_len..]
      .strip_prefix('.')
      .map(digits)
      .filter(|&len| len > 0);

    let (len, literal) = match frac_len {
      Some(frac) => {
        let len = int_len + 1 + frac;
        (len, rest[..len].parse().map(Literal::Float).ok())
      }
      None => (int_len, rest[..int_len].parse().map(Literal::Integer).ok()),
    };

    match literal {
      Some(literal) => Ok(Some(self.token(len, Token::Literal(literal)))),
      None => Err(self.fail(len, "integer out of range")),
    }
  }

  /// # Errors
  /// Fails with the first error, after lexing the whole input.
  pub fn collect_all(self) -> Result<'t, Vec<SpannedToken>> {
    let LexedResult { tokens, errors } = self.lex();
    match errors.into_iter().next() {
      Some(err) => Err(err),
      None => Ok(tokens),
    }
  }
}

impl<'t> Iterator for TokenStream<'t> {
  type Item = Result<'t, SpannedToken>;

  fn next(&mut self) -> Option<Self::Item> {
    self.next_token().transpose()
  }
}

/// Two characters first, so `==` is never read as `=` `=`.
const PUNCTUATION: &[(&str, Punctuation)] = &[
  ("=>", Punctuation::FatArrow),
  ("==", Punctuation::Eq),
  ("!=", Punctuation::Ne),
  ("&&", Punctuation::And),
  ("||", Punctuation::Or),
  ("<=", Punctuation::Le),
  (">=", Punctuation::Ge),
  ("**", Punctuation::Pow),
  ("+", Punctuation::Plus),
  ("-", Punctuation::Minus),
  ("*", Punctuation::Multiply),
  ("/", Punctuation::Div),
  ("%", Punctuation::Modulo),
  ("<", Punctuation::Lt),
  (">", Punctuation::Gt),
  ("|", Punctuation::BitOr),
  ("&", Punctuation::BitAnd),
  ("=", Punctuation::Equals),
  ("!", Punctuation::Bang),
  (",", Punctuation::Comma),
  (";", Punctuation::Semicolon),
  (":", Punctuation::Colon),
  (".", Punctuation::Dot),
  ("$", Punctuation::Dollar),
  ("#", Punctuation::Hash),
  ("{", Punctuation::OpenBrace),
  ("}", Punctuation::CloseBrace),
  ("(", Punctuation::OpenParen),
  (")", Punctuation::CloseParen),
  ("[", Punctuation::OpenSquareBracket),
  ("]", Punctuation::CloseSquareBracket),
];

/// The whole word is read first, so `trueValue` is an identifier.
fn classify(word: &str) -> Token {
  let keyword = match word {
    "true" => return Token::Literal(Literal::Boolean(true)),
    "false" => return Token::Literal(Literal::Boolean(false)),
    "null" => return Token::Literal(Literal::Null),
    "if" => Keyword::If,
    "else" => Keyword::Else,
    "object" => Keyword::Object,
    "class" => Keyword::Class,
    "method" => Keyword::Method,
    "import" => Keyword::Import,
    "describe" => Keyword::Describe,
    "test" => Keyword::Test,
    "assert" => Keyword::Assert,
    "const" => Keyword::Const,
    "let" => Keyword::Let,
    "self" => Keyword::This,
    "property" => Keyword::Property,
    "super" => Keyword::Super,
    "return" => Keyword::Return,
    "new" => Keyword::New,
    "inherits" => Keyword::Inherits,
    "override" => Keyword::Override,
    "fallible" => Keyword::Fallible,
    "try" => Keyword::Try,
    "abstract" => Keyword::Abstract,
    "mixin" => Keyword::Mixin,
    "with" => Keyword::With,
    "catch" => Keyword::Catch,
    "native" => Keyword::Native,
    _ => return Token::Ident,
  };
  Token::Keyword(keyword)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{T, cmt, ident, kw, lit};

  fn spans(tokens: &[SpannedToken]) -> Vec<(usize, usize)> {
    tokens.iter().map(|t| (t.span.from, t.span.to)).collect()
  }

  fn lex2(src: &str) -> Vec<SpannedToken> {
    TokenStream::new(src).collect_all().unwrap()
  }

  /// The text of every identifier: tokens carry none, it is cut by the span.
  fn words<'a>(src: &'a str, tokens: &[SpannedToken]) -> Vec<&'a str> {
    tokens
      .iter()
      .filter(|t| t.token == ident!())
      .map(|t| &src[t.span.from..t.span.to])
      .collect()
  }

  #[test]
  fn a_whole_program() {
    let src = "import trenes.*

class Deposito {
  const formaciones = []
  method agregarFormacion(unTren) { formaciones.add(unTren) }
  method vagonesMasPesados() { return formaciones.map({ tren => tren.vagonMasPesado() }) }
}
";
    let tokens = lex2(src);

    assert_eq!(
      words(src, &tokens),
      [
        "trenes",
        "Deposito",
        "formaciones",
        "agregarFormacion",
        "unTren",
        "formaciones",
        "add",
        "unTren",
        "vagonesMasPesados",
        "formaciones",
        "map",
        "tren",
        "tren",
        "vagonMasPesado",
      ]
    );

    assert_eq!(
      tokens,
      vec![
        kw!(Import),
        ident!(),
        T!(Dot),
        T!(Multiply),
        T!(Newline),
        T!(Newline),
        kw!(Class),
        ident!(),
        T![OpenBrace],
        T![Newline],
        kw!(Const),
        ident!(),
        T![Equals],
        T![OpenSquareBracket],
        T![CloseSquareBracket],
        T![Newline],
        kw!(Method),
        ident!(),
        T![OpenParen],
        ident!(),
        T![CloseParen],
        T![OpenBrace],
        ident!(),
        T![Dot],
        ident!(),
        T![OpenParen],
        ident!(),
        T![CloseParen],
        T![CloseBrace],
        T![Newline],
        kw!(Method),
        ident!(),
        T![OpenParen],
        T![CloseParen],
        T![OpenBrace],
        kw![Return],
        ident!(),
        T![Dot],
        ident!(),
        T![OpenParen],
        T![OpenBrace],
        ident!(),
        T![FatArrow],
        ident!(),
        T![Dot],
        ident!(),
        T![OpenParen],
        T![CloseParen],
        T![CloseBrace],
        T![CloseParen],
        T![CloseBrace],
        T![Newline],
        T![CloseBrace],
        T![Newline]
      ]
    );
  }

  #[test]
  fn tabs_and_carriage_returns_are_not_tokens() {
    assert_eq!(
      lex2("object dummy {\r\n\tconst age = 42 }"),
      vec![
        kw!(Object),
        ident!(),
        T!(OpenBrace),
        T!(Newline),
        kw!(Const),
        ident!(),
        T!(Equals),
        lit!(42),
        T!(CloseBrace)
      ]
    );
  }

  #[test]
  fn a_dot_belongs_to_a_number_only_before_a_digit() {
    assert_eq!(
      lex2("5.foo() 5.5"),
      vec![
        lit!(5),
        T!(Dot),
        ident!(),
        T!(OpenParen),
        T!(CloseParen),
        lit!(5.5),
      ]
    );
  }

  #[test]
  fn two_character_operators_win_over_one() {
    assert_eq!(
      lex2("== != => <= >= && || ** a=b a-1"),
      vec![
        T!(Eq),
        T!(Ne),
        T!(FatArrow),
        T!(Le),
        T!(Ge),
        T!(And),
        T!(Or),
        T!(Pow),
        ident!(),
        T!(Equals),
        ident!(),
        ident!(),
        T!(Minus),
        lit!(1),
      ]
    );
  }

  #[test]
  fn comments_and_strings() {
    let src = "x // fin\n/* a\nb */ \"it's\" 'say \"hi\"' \"\"";
    let tokens = lex2(src);
    assert_eq!(
      tokens,
      vec![
        ident!(),
        cmt!(),
        T!(Newline),
        cmt!(),
        lit!(@str),
        lit!(@str),
        lit!(@str),
      ]
    );

    // neither carries its text: it is cut from the source by the span
    let text_of = |kind: Token| -> Vec<&str> {
      tokens
        .iter()
        .filter(|t| t.token == kind)
        .map(|t| &src[t.span.from..t.span.to])
        .collect()
    };
    assert_eq!(text_of(cmt!()), ["// fin", "/* a\nb */"]);
    // the span keeps the quotes, so the empty string is two characters
    assert_eq!(text_of(lit!(@str)), ["\"it's\"", "'say \"hi\"'", "\"\""]);
  }

  #[test]
  fn what_a_token_prints_is_what_the_lexer_reads() {
    use crate::token::{Keyword::*, Punctuation::*};

    let keywords = [
      Const, Let, If, Else, Object, Class, Method, Import, Describe, Assert, Test, This, Property,
      Super, Return, New, Override, Mixin, Inherits, Fallible, Try, Abstract, With, Catch, Native,
    ];
    let punctuation = [
      Comma,
      Semicolon,
      Colon,
      Dot,
      Dollar,
      Hash,
      Plus,
      Minus,
      Multiply,
      Div,
      Modulo,
      Pow,
      Lt,
      Le,
      Gt,
      Ge,
      BitAnd,
      BitOr,
      Equals,
      Eq,
      Ne,
      And,
      Or,
      Bang,
      FatArrow,
      Newline,
      OpenBrace,
      CloseBrace,
      OpenParen,
      CloseParen,
      OpenSquareBracket,
      CloseSquareBracket,
    ];
    let tokens = keywords
      .into_iter()
      .map(Token::Keyword)
      .chain(punctuation.into_iter().map(Token::Punctuation));

    for token in tokens {
      assert_eq!(lex2(&token.to_string()), vec![token.clone()], "{token:?}");
    }
  }

  #[test]
  fn keywords_need_a_word_boundary() {
    let src = "self selfie true trueValue null nullable";
    let tokens = lex2(src);
    assert_eq!(
      tokens,
      vec![
        kw!(This),
        ident!(),
        lit!(true),
        ident!(),
        lit!(Null),
        ident!(),
      ]
    );
    assert_eq!(words(src, &tokens), ["selfie", "trueValue", "nullable"]);
  }

  #[test]
  fn an_identifier_may_start_like_a_literal() {
    let src = "trueValue falsey nullable";
    let tokens = lex2(src);
    assert_eq!(tokens, vec![ident!(), ident!(), ident!()]);
    assert_eq!(words(src, &tokens), ["trueValue", "falsey", "nullable"]);
  }

  #[test]
  fn spans_are_byte_offsets() {
    // `ñ` is two bytes, so `b` starts at 3 and not at 2
    let src = "ñ b";
    let tokens = lex2(src);
    assert_eq!(spans(&tokens), [(0, 2), (3, 4)]);
    assert_eq!(words(src, &tokens), ["ñ", "b"]);
  }

  #[test]
  fn bad_input_is_an_error() {
    for src in [
      "\"abierto",
      "\"cruza\nlinea\"",
      "/* abierto",
      "a @ b",
      "99999999999999999999",
    ] {
      assert!(TokenStream::new(src).collect_all().is_err(), "{src:?}");
    }
  }

  #[test]
  fn lexing_goes_on_after_an_error() {
    let lexed = TokenStream::new("a @ b ? \"x\n c").lex();

    let tokens: Vec<_> = lexed.tokens.iter().map(|t| t.token.clone()).collect();
    assert_eq!(
      tokens,
      [Token::Ident, Token::Ident, T!(Newline), Token::Ident,]
    );

    // each error covers the whole skipped region
    let errors: Vec<_> = lexed
      .errors
      .iter()
      .map(|e| (e.span.from, e.span.to, e.labels[0].1.as_str()))
      .collect();
    assert_eq!(
      errors,
      [
        (2, 3, "unexpected character"),
        (6, 7, "unexpected character"),
        (8, 10, "unterminated string"),
      ]
    );
  }
}
