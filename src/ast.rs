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

//! Abstract syntax tree for the Metamath language.
use indexmap::IndexSet;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

/// An AST node together with its location in the source file.
///
/// The `span` is a byte range in the node's source file; together with
/// `file_id`,  it identifies the node's origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<T> {
    /// ID of the file this node was parsed from.
    pub file_id: usize,
    /// The AST node.
    pub node: T,
    /// Byte range of the node in its source file.
    pub span: Range<usize>,
}

/// A parsed Metamath database consists of a sequence of statements.
///
/// The database also owns lists of identifiers and included files. Each
/// element of these lists is stored only once and subsequently referenced by
/// its index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Database {
    /// Identifiers: labels and math symbols.
    pub identifiers: IndexSet<Arc<str>>,
    /// Files included in the database.
    pub included_files: IndexSet<Arc<Path>>,
    /// Outermost scope statements.
    pub statements: Vec<Spanned<OutermostScopeStatement>>,
}

/// A statement appearing at the outermost scope of a database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutermostScopeStatement {
    /// A statement declaring meta-constants (`$c`).
    ConstantStatement(Vec<usize>),
    /// An include command (`$[ filename $]`).
    IncludeStatement(usize),
    /// Any other statement: a block, hypothesis, axiom, or provable statement.
    Statement(Statement),
}

/// A statement other than a meta-constant declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    /// An axiom statement (`$a`).
    AxiomStatement {
        /// The statement's label.
        label: usize,
        /// The axiom's typecode.
        typecode: usize,
        /// The axiom's expression.
        expression: Vec<usize>,
    },
    /// A `${ ... $}` block containing statements nested within it..
    BlockStatement(Vec<Spanned<Statement>>),
    /// A `$d` statement declaring pairwise-disjoint meta-variables.
    DisjointStatement(Vec<usize>),
    /// An essential hypothesis (`$e`).
    EssentialStatement {
        /// The statement's label.
        label: usize,
        /// The hypothesis' typecode.
        typecode: usize,
        /// The hypothesis' expression.
        expression: Vec<usize>,
    },
    /// A floating hypothesis (`$f`).
    FloatingStatement {
        /// The statement's label.
        label: usize,
        /// The typecode of the meta-variable, e.g. `wff`.
        typecode: usize,
        /// The meta-variable.
        variable: usize,
    },
    /// A provable statement (`$p`) with either a compressed or an uncompressed
    /// proof.
    ProvableStatement {
        /// The statement's label.
        label: usize,
        /// The assertion's typecode.
        typecode: usize,
        /// The assertion's expression.
        expression: Vec<usize>,
        /// The proof of the assertion.
        proof: Proof,
    },
    /// A `$v` statement declaring meta-variables.
    VariableStatement(Vec<usize>),
}

/// The proof of a provable statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    /// A compressed proof consisting of the referenced labels in a `( ... )`
    /// list, followed by an uppercase proof block.
    CompressedProof {
        /// The labels referenced in the compressed proof block.
        labels: Vec<usize>,
        /// The characters of the compressed proof block, e.g. `AB?CD`.
        compressed_proof_block: String,
    },
    /// An uncompressed proof consisting of a sequence of labels (or `?` for
    /// unknown steps) applied in order.
    UncompressedProof(Vec<usize>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn axiom_statement() {
        let mut database = parse("label $a typecode math_symbol_1 math_symbol_2 $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::AxiomStatement {
                label: database.get_or_create_identifier_index("label"),
                typecode: database.get_or_create_identifier_index("typecode"),
                expression: vec![
                    database.get_or_create_identifier_index("math_symbol_1"),
                    database.get_or_create_identifier_index("math_symbol_2"),
                ],
            }),
            span: 0..48,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn block_statement() {
        let database = parse("${ ${ $} $}").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::BlockStatement(vec![Spanned {
                file_id: 0,
                node: Statement::BlockStatement(vec![]),
                span: 3..8,
            }])),
            span: 0..11,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn compressed_proof() {
        let mut database = parse("theorem $p is-true Something $= ( lemma ) AB ?D $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::ProvableStatement {
                label: database.get_or_create_identifier_index("theorem"),
                typecode: database.get_or_create_identifier_index("is-true"),
                expression: vec![database.get_or_create_identifier_index("Something")],
                proof: Proof::CompressedProof {
                    labels: vec![database.get_or_create_identifier_index("lemma")],
                    compressed_proof_block: String::from("AB?D"),
                },
            }),
            span: 0..50,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn constant_statement() {
        let mut database = parse("$c a b $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::ConstantStatement(vec![
                database.get_or_create_identifier_index("a"),
                database.get_or_create_identifier_index("b"),
            ]),
            span: 0..9,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn disjoint_statement() {
        let mut database = parse("$d x y z $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::DisjointStatement(vec![
                database.get_or_create_identifier_index("x"),
                database.get_or_create_identifier_index("y"),
                database.get_or_create_identifier_index("z"),
            ])),
            span: 0..11,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn essential_statement() {
        let mut database = parse("label $e typecode math_symbol_1 math_symbol_2 $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::EssentialStatement {
                label: database.get_or_create_identifier_index("label"),
                typecode: database.get_or_create_identifier_index("typecode"),
                expression: vec![
                    database.get_or_create_identifier_index("math_symbol_1"),
                    database.get_or_create_identifier_index("math_symbol_2"),
                ],
            }),
            span: 0..48,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn floating_statement() {
        let mut database = parse("label $f typecode variable $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::FloatingStatement {
                label: database.get_or_create_identifier_index("label"),
                typecode: database.get_or_create_identifier_index("typecode"),
                variable: database.get_or_create_identifier_index("variable"),
            }),
            span: 0..29,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn include_statement() {
        let mut database = parse("$[ main.mm $]").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::IncludeStatement(
                database.get_or_create_identifier_index("main.mm"),
            ),
            span: 0..13,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn variable_statement() {
        let mut database = parse("$v x y $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::VariableStatement(vec![
                database.get_or_create_identifier_index("x"),
                database.get_or_create_identifier_index("y"),
            ])),
            span: 0..9,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }

    #[test]
    fn provable_statement() {
        let mut database = parse("theorem $p is-true Something $= lemma ? lemma $.").unwrap();
        let expected = vec![Spanned {
            file_id: 0,
            node: OutermostScopeStatement::Statement(Statement::ProvableStatement {
                label: database.get_or_create_identifier_index("theorem"),
                typecode: database.get_or_create_identifier_index("is-true"),
                expression: vec![database.get_or_create_identifier_index("Something")],
                proof: Proof::UncompressedProof(vec![
                    database.get_or_create_identifier_index("lemma"),
                    database.get_or_create_identifier_index("?"),
                    database.get_or_create_identifier_index("lemma"),
                ]),
            }),
            span: 0..48,
        }];
        assert_eq!(database.statements, expected.as_slice());
    }
}
