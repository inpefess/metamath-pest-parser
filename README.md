# Metamath pest parser

A parser for the [Metamath](https://us.metamath.org/) language,
implemented using [pest](https://pest.rs/).

The [PEG file](src/metamath.pest) is mostly based on [Appendix
E](https://us.metamath.org/downloads/metamath.pdf#appendix.E) of the
Metamath book. Notable differences are:

* explicit whitespace between tokens. In pest, built-in `WHITESPACE`
  and `COMMENT` rules allow _zero or more_ whitespace characters or
  comments between tokens, and it cannot be changed to _one or more_
* no `assert-statement` (grouping `axiom-statement` and
  `provable-statement`) and `hypothesis-statement` (grouping
  `floating-statement` and` essential-statement`). Although
  conceptually useful, these rules are unnecessary for parsing.
* explicit rule for `expression` as a possibly empty sequence of math
  symbols added. The book mentions expressions but not in the EBNF
* explicit rule for `label-list` as the first part of a compressed
  proof. The book mentions the same but not in the EBNF
* question mark denoting incomplete steps in uncompressed proofs is a
  token, not a discardable terminal symbol
* no dedicated rules for `variable`, `typecode`, `constant` or
  `filename` - they are all `math_symbol`
* comments cannot include `$(` (mentioned in the book, but not in the
  EBNF)

Other notable design choices:

* this parser skips all comments. No special treatment is given for
  typesetting comments `$t` and additional information comments `$j`
* comments must be followed by whitespace; they cannot end directly
  at end-of-file (restriction allowed by Metamath language
  specification)
* path references in file inclusion commands are treated as relative
  to the parser's process working directory (Metamath language
  specification explicitly leaves this unspecified).

## How does this crate compare to metamath-knife

It does not.
[metamath-knife](https://github.com/metamath/metamath-knife) is much
more than a parser, it is an amazing and extremely fast Metamath
verifier and processing tool (e.g. it can also validate typesetting
comments `$t` and do other things). But ability to process
[set.mm](https://github.com/metamath/set.mm) in fractions of second
(for comparison, `metamath-pest-parser` does only parsing in around
two seconds) comes with a cost. If you need a Metamath parser as a
part of another Rust project, reusing `metamath-knife`'s codebase
would not be particularly straightforward. But you could give
`metamath-pest-parser` a try.

## How to use

Call [`parse`](parser::parse) to parse a text string. Note that
preprocessing is done separately, so all file inclusion commands (`$[
filename $]`) are left as they are. Use
[`preprocess`](parser::Database::preprocess) to resolve them. All
identifiers are stored in an [`index`](parser::Database::identifiers)
and referenced by the corresponding AST nodes.

```
# use anyhow::Result;
# fn main () -> Result<()> {
use metamath_pest_parser::ast::OutermostScopeStatement;
use metamath_pest_parser::parser::parse;

let database = parse("$c wff $.")?;
if let OutermostScopeStatement::ConstantStatement(constants) =
    &database.statements()[0].node {
    assert_eq!(&*database.identifiers()[constants[0]], "wff");
}
# Ok(()) }
```

## License

Licensed under either of

 * Apache License, Version 2.0
   ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
 * MIT license
   ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.

To report a bug, request a feature or ask for help, open an
[issue](https://codeberg.org/inpefess/metamath-pest-parser/issues).

If you want to contribute code, be sure to review the [Contribution
Guidelines](CONTRIBUTING.md). This project adheres to Contributor
Covenant [Code of Conduct](CODE_OF_CONDUCT.md). By participating, you
are expected to uphold this code.
