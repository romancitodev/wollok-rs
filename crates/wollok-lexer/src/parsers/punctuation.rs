use winnow::{Parser, combinator::alt};

use crate::{
  error::{Result, Src},
  parsers::TokenParser,
  token::{Punctuation, Span, SpannedToken, Token},
};

pub struct PunctuationParser;

impl TokenParser for PunctuationParser {
  fn parse<'t>(input: &mut Src<'t>) -> Result<'t, Option<SpannedToken>> {
    alt([
      // Operadores de dos caracteres primero
      "=>".value(Punctuation::FatArrow),
      "==".value(Punctuation::Eq),
      "!=".value(Punctuation::Ne),
      "&&".value(Punctuation::And),
      "||".value(Punctuation::Or),
      "<=".value(Punctuation::Le),
      ">=".value(Punctuation::Ge),
      "**".value(Punctuation::Pow),
      // Operadores aritméticos
      "+".value(Punctuation::Plus),
      "-".value(Punctuation::Minus),
      "*".value(Punctuation::Multiply),
      "/".value(Punctuation::Div),
      "%".value(Punctuation::Modulo),
      // Comparación de un caracter
      "<".value(Punctuation::Lt),
      ">".value(Punctuation::Gt),
      // // Operadores bitwise
      "|".value(Punctuation::BitOr),
      "&".value(Punctuation::BitAnd),
      // Operadores de un caracter
      "=".value(Punctuation::Equals),
      "!".value(Punctuation::Bang),
      ",".value(Punctuation::Comma),
      ";".value(Punctuation::Semicolon),
      ":".value(Punctuation::Colon),
      ".".value(Punctuation::Dot),
      "$".value(Punctuation::Dollar),
      "#".value(Punctuation::Hash),
      // Delimitadores
      "{".value(Punctuation::OpenBrace),
      "}".value(Punctuation::CloseBrace),
      "(".value(Punctuation::OpenParen),
      ")".value(Punctuation::CloseParen),
      "[".value(Punctuation::OpenSquareBracket),
      "]".value(Punctuation::CloseSquareBracket),
      // Whitespace especial
      "\n".value(Punctuation::Newline),
      "\t".value(Punctuation::Identation),
    ])
    .with_span()
    .map(|(punct, span)| {
      Some(SpannedToken::new(
        Span::from(span),
        Token::Punctuation(punct),
      ))
    })
    .parse_next(input)
  }
}
