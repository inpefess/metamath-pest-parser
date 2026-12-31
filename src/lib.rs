// Copyright 2026 Boris Shminke
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! A [pest](https://pest.rs/) parser for
//! the [Metamath](https://us.metamath.org/) language.
//!
//! Call [`parse`](parser::parse) to parse a text string.
//! Note that preprocessing is done separately, so all file inclusion
//! commands (`$[ filename $]`) are left as they are.
//! Use [`preprocess`](parser::Database::preprocess) to resolve them.
//! All identifiers are stored in an [`index`](parser::Database::identifiers)
//! and referenced by the corresponding AST nodes.
//!
//! ```
//! use metamath_pest_parser::ast::OutermostScopeStatement;
//! use metamath_pest_parser::parser::parse;
//!
//! let database = parse("$c wff $.").unwrap();
//! if let OutermostScopeStatement::ConstantStatement(ref constants) =
//!     database.statements()[0].node {
//!     assert_eq!(&*database.identifiers()[constants[0]], "wff");
//! }
//! ```

pub mod ast;
mod grammar;
pub mod parser;
pub mod parsing_error;
