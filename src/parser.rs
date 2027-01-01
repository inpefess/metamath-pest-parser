// Copyright 2026-2027 Boris Shminke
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

//! Parsing and preprocessing of Metamath databases.

use crate::ast::{OutermostScopeStatement, Proof, Spanned, Statement};
use crate::grammar::{MetamathParser, Rule};
use crate::parse_error::ParseError;
use indexmap::IndexSet;
use pest::Parser as _;
use pest::iterators::Pair;
use std::collections::VecDeque;
use std::fs;
use std::mem::take;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Default database filename.
const DEFAULT_DATABASE_FILENAME: &str = "main.mm";

/// A parsed Metamath database consists of a sequence of statements.
///
/// The database also owns lists of identifiers and included files. Each
/// element of these lists is stored only once and subsequently referenced by
/// its index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Database {
    /// Identifiers: labels and math symbols.
    identifiers: IndexSet<Arc<str>>,
    /// Files included in the database.
    included_files: IndexSet<Arc<Path>>,
    /// Outermost scope statements.
    statements: Vec<Spanned<OutermostScopeStatement>>,
}

/// Items for iteratively processing nesting blocks.
enum ProcessingItem<'i> {
    /// Signal to take `child_count` next items and create a block from them.
    EndBlockSignal {
        /// Block statement span in the source code.
        span: Range<usize>,
        /// Number of child statements in the block.
        child_count: usize,
    },
    /// Normal pest pair.
    PestPair(Pair<'i, Rule>),
}

impl Database {
    /// Gets statements of a parsed contents of the specified file starting
    /// with current database state of identifiers and included files.
    fn get_included_statements(
        &mut self,
        include_path: &Path,
    ) -> Result<Vec<Spanned<OutermostScopeStatement>>, ParseError> {
        let database = Database {
            identifiers: take(&mut self.identifiers),
            included_files: take(&mut self.included_files),
            statements: vec![],
        };
        let mut included_database = database;
        let result = included_database.parse_file(include_path);
        self.identifiers = included_database.identifiers;
        self.included_files = included_database.included_files;
        match result {
            Ok(()) => Ok(included_database.statements),
            Err(error) => Err(error),
        }
    }

    /// Finds an existing `identifier` or adds a new one, returning its index.
    pub(crate) fn get_or_create_identifier_index(&mut self, identifier: &str) -> usize {
        if let Some(index) = self.identifiers.get_index_of(identifier) {
            return index;
        }
        self.identifiers.insert(Arc::from(identifier));
        self.identifiers.len() - 1
    }

    /// Gets identifiers occurring in the database.
    #[must_use = "getter"]
    pub fn identifiers(&self) -> &IndexSet<Arc<str>> {
        &self.identifiers
    }

    /// Replaces file inclusion commands `$[ filename $]` with the contents of
    /// the corresponding files.
    fn include_files(&mut self) -> Result<(), ParseError> {
        let mut new_statements = vec![];
        let mut old_statements =
            <VecDeque<Spanned<OutermostScopeStatement>>>::from(take(&mut self.statements));
        while let Some(statement) = old_statements.pop_front() {
            if let Spanned {
                node: OutermostScopeStatement::IncludeStatement(filename),
                ..
            } = statement
            {
                let included_statements =
                    self.get_included_statements(&PathBuf::from(&*self.identifiers[filename]))?;
                for included_statement in included_statements.into_iter().rev() {
                    old_statements.push_front(included_statement);
                }
            } else {
                new_statements.push(statement);
            }
        }
        self.statements = new_statements;
        Ok(())
    }

    /// Gets files included in the database.
    #[must_use = "getter"]
    pub fn included_files(&self) -> &IndexSet<Arc<Path>> {
        &self.included_files
    }

    /// Creates a new Metamath database.
    ///
    /// Default file name is `main.mm`.
    fn new() -> Database {
        Database {
            identifiers: IndexSet::new(),
            included_files: IndexSet::from([Arc::from(Path::new(DEFAULT_DATABASE_FILENAME))]),
            statements: vec![],
        }
    }

    /// Parses `input` as if it came from the file identified by `file_id`.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError::Syntax`] if `input` is not a syntactically
    /// valid Metamath database.
    fn parse(&mut self, input: &str, file_id: usize) -> Result<(), ParseError> {
        for pair in MetamathParser::parse(Rule::database, input)
            .map_err(|error| {
                ParseError::from_pest_error(&error, (*self.included_files[file_id]).to_path_buf())
            })?
            .flat_map(Pair::into_inner)
            .filter(|statement| statement.as_rule() != Rule::EOI)
        {
            let span = pair.as_span();
            let node = self.parse_outermost_statement(pair, file_id);
            self.statements.push(Spanned {
                file_id,
                node,
                span: span.start()..span.end(),
            });
        }
        Ok(())
    }

    /// Collects the child pairs of a pair as interned identifiers, e.g. the
    /// symbols representing constants or variables in a list.
    fn parse_expression(&mut self, pair: Pair<Rule>) -> Vec<usize> {
        pair.into_inner()
            .map(|token| self.get_or_create_identifier_index(token.as_str()))
            .collect()
    }

    /// Reads and parses the contents of the file at `path`.
    ///
    /// If `path` is already in [`included_files`](Database::included_files),
    /// the file is skipped. Otherwise, its path is added to the list.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError::Io`] if the file cannot be read, and a
    /// [`ParseError::Syntax`] if its content is not a syntactically valid
    /// Metamath database.
    fn parse_file(&mut self, path: &Path) -> Result<(), ParseError> {
        if self.included_files.contains(path) {
            return Ok(());
        }
        let input = fs::read_to_string(path).map_err(|source| ParseError::Io {
            path: path.into(),
            source,
        })?;
        self.included_files.insert(path.into());
        let new_file_id = self.included_files.len() - 1;
        self.parse(&input, new_file_id)?;
        Ok(())
    }

    /// Parses a pair representing a labelled statement into the corresponding
    /// [`Statement`] variant.
    #[allow(clippy::unreachable)]
    fn parse_labelled_statement(&mut self, statement: Pair<Rule>) -> Statement {
        let rule = statement.as_rule();
        let mut pairs = statement.into_inner();
        let label = self.get_or_create_identifier_index(pairs.next().unwrap().as_str());
        let typecode = self.get_or_create_identifier_index(pairs.next().unwrap().as_str());
        match rule {
            Rule::floating_statement => Statement::FloatingStatement {
                label,
                typecode,
                variable: self.get_or_create_identifier_index(pairs.next().unwrap().as_str()),
            },
            Rule::essential_statement => Statement::EssentialStatement {
                label,
                typecode,
                expression: self.parse_expression(pairs.next().unwrap()),
            },
            Rule::provable_statement => {
                let expression = pairs.next().unwrap();
                let proof = pairs.next().unwrap();
                Statement::ProvableStatement {
                    label,
                    typecode,
                    expression: self.parse_expression(expression),
                    proof: self.parse_proof(proof),
                }
            }
            Rule::axiom_statement => Statement::AxiomStatement {
                label,
                typecode,
                expression: self.parse_expression(pairs.next().unwrap()),
            },
            _ => unreachable!("unexpected labelled statement rule {rule:?}"),
        }
    }

    /// Parses a pair representing an outermost scope statement into an
    /// [`OutermostScopeStatement`].
    fn parse_outermost_statement(
        &mut self,
        statement_pair: Pair<'_, Rule>,
        file_id: usize,
    ) -> OutermostScopeStatement {
        match statement_pair.as_rule() {
            Rule::include_statement => {
                OutermostScopeStatement::IncludeStatement(self.get_or_create_identifier_index(
                    statement_pair.into_inner().next().unwrap().as_str(),
                ))
            }
            Rule::constant_statement => {
                OutermostScopeStatement::ConstantStatement(self.parse_expression(statement_pair))
            }
            _ => OutermostScopeStatement::Statement(self.parse_statement(statement_pair, file_id)),
        }
    }

    /// Parses a pair representing the proof of a provable statement.
    #[allow(clippy::unreachable)]
    fn parse_proof(&mut self, proof: Pair<Rule>) -> Proof {
        match proof.as_rule() {
            Rule::uncompressed_proof => Proof::UncompressedProof(
                proof
                    .into_inner()
                    .map(|token| match token.as_rule() {
                        Rule::label => Some(self.get_or_create_identifier_index(token.as_str())),
                        _ => None,
                    })
                    .collect(),
            ),
            Rule::compressed_proof => {
                let mut pairs = proof.into_inner();
                let labels = self.parse_expression(pairs.next().unwrap());
                let block: String = pairs.map(|block| block.as_str()).collect();
                Proof::CompressedProof {
                    labels,
                    compressed_proof_block: block,
                }
            }
            _ => {
                unreachable!("unexpected proof rule {:?}", proof.as_rule());
            }
        }
    }

    /// Parses a pair representing a statement into a [`Statement`].
    #[allow(clippy::unreachable)]
    fn parse_statement(&mut self, pair: Pair<Rule>, file_id: usize) -> Statement {
        let mut unprocessed_items = Vec::from([ProcessingItem::PestPair(pair)]);
        let mut processed_items = Vec::new();
        while let Some(item) = unprocessed_items.pop() {
            match item {
                ProcessingItem::PestPair(pest_pair) => {
                    let rule = pest_pair.as_rule();
                    let span = pest_pair.as_span();
                    let byte_range = span.start()..span.end();
                    if rule == Rule::block {
                        let children: Vec<_> = pest_pair.into_inner().collect();
                        unprocessed_items.push(ProcessingItem::EndBlockSignal {
                            span: byte_range,
                            child_count: children.len(),
                        });
                        for child in children.into_iter().rev() {
                            unprocessed_items.push(ProcessingItem::PestPair(child));
                        }
                    } else {
                        let node = match rule {
                            Rule::variable_statement => {
                                Statement::VariableStatement(self.parse_expression(pest_pair))
                            }
                            Rule::disjoint_statement => {
                                Statement::DisjointStatement(self.parse_expression(pest_pair))
                            }
                            Rule::floating_statement
                            | Rule::essential_statement
                            | Rule::axiom_statement
                            | Rule::provable_statement => self.parse_labelled_statement(pest_pair),
                            _ => unreachable!("unexpected statement rule {rule:?}"),
                        };
                        processed_items.push(Spanned {
                            file_id,
                            node,
                            span: byte_range,
                        });
                    }
                }
                ProcessingItem::EndBlockSignal { span, child_count } => {
                    let block_children =
                        processed_items.split_off(processed_items.len() - child_count);
                    processed_items.push(Spanned {
                        file_id,
                        node: Statement::BlockStatement(block_children),
                        span,
                    });
                }
            }
        }
        processed_items.pop().unwrap().node
    }

    /// Replaces file inclusion commands `$[ filename $]` with the contents of
    /// the corresponding files. Only the first reference to a given file is
    /// included; any later references to the same file (whether in the
    /// top-level file or in included files) cause the inclusion command to be
    /// ignored (treated like white space). A file self-reference is ignored,
    /// as is any reference to the top-level file (to avoid loops). All
    /// included files are listed in
    /// [`included_files`](Database::included_files).
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError::Io`] if a file cannot be read, and a
    /// [`ParseError::Syntax`] if its content is not a syntactically valid
    /// Metamath database.
    pub fn preprocess(&mut self) -> Result<(), ParseError> {
        let mut preprocessed_database = self.clone();
        preprocessed_database.include_files()?;
        *self = preprocessed_database;
        Ok(())
    }

    /// Gets database outermost scope statements.
    #[must_use = "getter"]
    pub fn statements(&self) -> &[Spanned<OutermostScopeStatement>] {
        &self.statements
    }
}

impl Default for Database {
    fn default() -> Self {
        Self::new()
    }
}

/// Parses a Metamath database from `input`.
///
/// The returned database contains exactly one file, named `main.mm`. All
/// statements refer to this file by its index (zero).
///
/// File inclusion commands `$[ filename $]` are retained as
/// [`IncludeStatement`](crate::ast::OutermostScopeStatement::IncludeStatement)
/// nodes. Use [`Database::preprocess`] to replace them with the contents of
/// the included files.
///
/// # Errors
///
/// Returns a [`ParseError::Syntax`] if `input` is not a syntactically
/// valid Metamath database.
///
/// # Examples
///
/// ```
/// # use anyhow::Result;
/// # fn main () -> Result<()> {
/// use metamath_pest_parser::ast::OutermostScopeStatement;
/// use metamath_pest_parser::parser::parse;
///
/// let database = parse("$[ filename $] $c constant $.")?;
/// assert_eq!(database.included_files().len(), 1);
/// assert_eq!(&*database.included_files()[0].as_os_str(), "main.mm");
/// assert_eq!(
///    database.statements()[0].node,
///    OutermostScopeStatement::IncludeStatement(0)
/// );
/// # Ok(()) }
/// ```
pub fn parse(input: &str) -> Result<Database, ParseError> {
    let mut database = Database::default();
    database.parse(input, 0)?;
    Ok(database)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use tempfile::NamedTempFile;

    /// Produces a pair of an arbitrary non-silent rule.
    fn constant_statement_pair() -> Pair<'static, Rule> {
        let mut pairs = MetamathParser::parse(Rule::constant_statement, "$c x y $.").unwrap();
        pairs.next().unwrap()
    }

    #[test]
    fn include_invalid_file() {
        let mut included_file = NamedTempFile::new().unwrap();
        let included_filename = included_file.path().to_str().unwrap();
        let mut database = Database::default();
        let new_identifier = database.get_or_create_identifier_index(included_filename);
        database.statements.push(Spanned {
            file_id: 0,
            node: OutermostScopeStatement::IncludeStatement(new_identifier),
            span: 1..2,
        });
        included_file
            .write_all(&"$c $.".to_owned().into_bytes())
            .unwrap();
        let error = database.preprocess().unwrap_err();
        assert!(matches!(error, ParseError::Syntax { .. }));
    }

    #[test]
    #[should_panic(expected = "unexpected labelled statement rule")]
    fn labelled_statement_guard_fires() {
        let mut database = Database::default();
        database.parse_labelled_statement(constant_statement_pair());
    }

    #[test]
    #[should_panic(expected = "unexpected statement rule")]
    fn statement_guard_fires() {
        let mut database = Database::default();
        database.parse_statement(constant_statement_pair(), 0);
    }

    #[test]
    #[should_panic(expected = "unexpected proof rule")]
    fn proof_guard_fires() {
        let mut database = Database::default();
        database.parse_proof(constant_statement_pair());
    }

    #[test]
    fn parse_io_error() {
        let mut database = Database::default();
        let nonexistent_path = Path::new("this-file-does-not-exist");
        let error = database.parse_file(nonexistent_path).unwrap_err();
        assert!(matches!(&error, ParseError::Io { .. }));
    }

    #[test]
    fn parse_syntax_error() {
        let error = parse("$c a").unwrap_err();
        assert!(matches!(
            &error,
            ParseError::Syntax {
                line: 1,
                column: 1,
                ..
            }
        ));
    }

    #[test]
    fn preprocess_with_self_reference() {
        let mut included_file = NamedTempFile::new().unwrap();
        let included_filename = included_file.path().to_str().unwrap();
        let mut database = Database::default();
        let new_identifier = database.get_or_create_identifier_index(included_filename);
        database.statements.push(Spanned {
            file_id: 0,
            node: OutermostScopeStatement::IncludeStatement(new_identifier),
            span: 0..1,
        });
        included_file
            .write_all(&format!("$c test $. $[ {included_filename} $]").into_bytes())
            .unwrap();
        database.preprocess().unwrap();
        assert_eq!(
            database.statements[0].node,
            OutermostScopeStatement::ConstantStatement(vec![
                database.identifiers().get_index_of("test").unwrap()
            ])
        );
        assert_eq!(database.included_files().len(), 2);
    }
}
