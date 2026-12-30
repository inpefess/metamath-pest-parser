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

//! Parsing and preprocessing of Metamath databases.

use crate::ast::{Database, OutermostScopeStatement, Proof, Spanned, Statement};
use crate::error::ParsingError;
use crate::grammar::{MetamathParser, Rule};
use indexmap::IndexSet;
use pest::Parser as _;
use pest::error::{Error as PestError, LineColLocation};
use pest::iterators::Pair;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Configurable parsing parameters.
struct ParsingConfig {
    /// Maximum nesting depth of `${ ... $}` blocks blocks allowed during
    /// parsing.
    max_block_nesting: usize,
    /// Maximum depth of `$[ file $]` inclusion chains allowed during
    /// preprocessing.
    max_inclusion_depth: usize,
}

impl Default for ParsingConfig {
    fn default() -> Self {
        ParsingConfig {
            max_inclusion_depth: 100,
            max_block_nesting: 1000,
        }
    }
}

impl Database {
    /// Finds an existing `identifier` or adds a new one, returning its index.
    pub(crate) fn get_or_create_identifier_index(&mut self, identifier: &str) -> usize {
        if let Some(index) = self.identifiers.get_index_of(identifier) {
            return index;
        }
        self.identifiers.insert(Arc::from(identifier));
        self.identifiers.len() - 1
    }

    /// Appends the parsed and preprocessed contents of the file specified by
    /// `include_path` to the database. Works recursively and relies on depth
    /// control in `Database::include_files`.
    fn include_file(
        &mut self,
        include_path: &Path,
        inclusion_depth: usize,
        config: &ParsingConfig,
    ) -> Result<(), ParsingError> {
        let statements = self.statements.clone();
        self.statements = vec![];
        self.parse_file(include_path, config)?;
        self.include_files(inclusion_depth + 1, config)?;
        self.statements.splice(0..0, statements);
        Ok(())
    }

    /// Replaces file inclusion commands `$[ filename $]` with the contents of
    /// the corresponding files. Works recursively, with `inclusion_depth`
    /// controlling the recursion depth.
    fn include_files(
        &mut self,
        inclusion_depth: usize,
        config: &ParsingConfig,
    ) -> Result<(), ParsingError> {
        let original_statements = self.statements.clone();
        self.statements = vec![];
        for statement in original_statements {
            if let Spanned {
                node: OutermostScopeStatement::IncludeStatement(filename),
                ..
            } = statement
            {
                if inclusion_depth > config.max_inclusion_depth {
                    return Err(ParsingError::Syntax {
                        message: format!(
                            "maximal include depth of {} exceeded",
                            config.max_inclusion_depth
                        ),
                        path: (*self.included_files[statement.file_id]).to_path_buf(),
                        position: (statement.span.start, statement.span.end),
                    });
                }
                self.include_file(
                    &PathBuf::from(&*self.identifiers[filename]),
                    inclusion_depth,
                    config,
                )?;
            } else {
                self.statements.push(statement);
            }
        }
        Ok(())
    }

    /// Creates a new Metamath database.
    ///
    /// Default file name is `main.mm`.
    ///
    /// # Examples
    ///
    /// ```
    /// use metamath_pest_parser::ast::Database;
    ///
    /// let database = Database::default();
    /// assert_eq!(database.identifiers.len(), 0);
    /// assert_eq!(database.statements.len(), 0);
    /// assert_eq!(&*database.included_files[0].as_os_str(), "main.mm");
    /// ```
    fn new() -> Database {
        Database {
            identifiers: IndexSet::new(),
            included_files: IndexSet::from([Arc::from(Path::new("main.mm"))]),
            statements: vec![],
        }
    }

    /// Parses `input` as if it came from the file identified by `file_id`.
    ///
    /// # Errors
    ///
    /// Returns a [`ParsingError::Syntax`] if `input` is not a syntactically
    /// valid Metamath database.
    fn parse(
        &mut self,
        input: &str,
        file_id: usize,
        config: &ParsingConfig,
    ) -> Result<(), ParsingError> {
        for pair in MetamathParser::parse(Rule::database, input)
            .map_err(|error| syntax_error(&error, (*self.included_files[file_id]).to_path_buf()))?
            .flat_map(Pair::into_inner)
            .filter(|statement| statement.as_rule() != Rule::EOI)
        {
            let span = pair.as_span();
            let node = self.parse_outermost_statement(pair, config, file_id)?;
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
    /// Returns a [`ParsingError::Io`] if the file cannot be read, and a
    /// [`ParsingError::Syntax`] if its content is not a syntactically valid
    /// Metamath database.
    fn parse_file(&mut self, path: &Path, config: &ParsingConfig) -> Result<(), ParsingError> {
        if self.included_files.contains(path) {
            return Ok(());
        }
        let input = fs::read_to_string(path).map_err(|source| ParsingError::Io {
            path: path.into(),
            source,
        })?;
        self.included_files.insert(path.into());
        let new_file_id = self.included_files.len() - 1;
        self.parse(&input, new_file_id, config)?;
        Ok(())
    }

    /// Parses a pair representing a labelled statement into the corresponding
    /// [`Statement`] variant.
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
        config: &ParsingConfig,
        file_id: usize,
    ) -> Result<OutermostScopeStatement, ParsingError> {
        match statement_pair.as_rule() {
            Rule::include_statement => Ok(OutermostScopeStatement::IncludeStatement(
                self.get_or_create_identifier_index(
                    statement_pair.into_inner().next().unwrap().as_str(),
                ),
            )),
            Rule::constant_statement => Ok(OutermostScopeStatement::ConstantStatement(
                self.parse_expression(statement_pair),
            )),
            _ => Ok(OutermostScopeStatement::Statement(self.parse_statement(
                statement_pair,
                0,
                config,
                file_id,
            )?)),
        }
    }

    /// Parses a pair representing the proof of a provable statement.
    fn parse_proof(&mut self, proof: Pair<Rule>) -> Proof {
        match proof.as_rule() {
            Rule::uncompressed_proof => Proof::UncompressedProof(self.parse_expression(proof)),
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
    fn parse_statement(
        &mut self,
        pair: Pair<Rule>,
        block_nesting_depth: usize,
        config: &ParsingConfig,
        file_id: usize,
    ) -> Result<Statement, ParsingError> {
        match pair.as_rule() {
            Rule::block => {
                if block_nesting_depth >= config.max_block_nesting {
                    let (line, column) = pair.as_span().start_pos().line_col();
                    return Err(ParsingError::Syntax {
                        message: format!(
                            "maximal block nesting depth of {} exceeded",
                            config.max_block_nesting
                        ),
                        path: PathBuf::from(&*self.included_files[0]),
                        position: (line, column),
                    });
                }
                let mut statements = Vec::new();
                for inner in pair.into_inner() {
                    let span = inner.as_span();
                    let node =
                        self.parse_statement(inner, block_nesting_depth + 1, config, file_id)?;
                    statements.push(Spanned {
                        file_id,
                        node,
                        span: span.start()..span.end(),
                    });
                }
                Ok(Statement::BlockStatement(statements))
            }
            Rule::variable_statement => {
                Ok(Statement::VariableStatement(self.parse_expression(pair)))
            }
            Rule::disjoint_statement => {
                Ok(Statement::DisjointStatement(self.parse_expression(pair)))
            }
            Rule::floating_statement
            | Rule::essential_statement
            | Rule::axiom_statement
            | Rule::provable_statement => Ok(self.parse_labelled_statement(pair)),
            _ => unreachable!("unexpected statement rule {:?}", pair.as_rule()),
        }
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
    /// Returns a [`ParsingError::Io`] if a file cannot be read, and a
    /// [`ParsingError::Syntax`] if its content is not a syntactically valid
    /// Metamath database.
    pub fn preprocess(&mut self) -> Result<(), ParsingError> {
        self.include_files(0, &ParsingConfig::default())?;
        Ok(())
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
/// Returns a [`ParsingError::Syntax`] if `input` is not a syntactically
/// valid Metamath database.
///
/// # Examples
///
/// ```
/// use metamath_pest_parser::ast::OutermostScopeStatement;
/// use metamath_pest_parser::parser::parse;
///
/// let database = parse("$[ filename $] $c constant $.").unwrap();
/// assert_eq!(database.included_files.len(), 1);
/// assert_eq!(&*database.included_files[0].as_os_str(), "main.mm");
/// assert_eq!(
///    database.statements[0].node,
///    OutermostScopeStatement::IncludeStatement(0)
/// );
/// ```
pub fn parse(input: &str) -> Result<Database, ParsingError> {
    let mut database = Database::default();
    database.parse(input, 0, &ParsingConfig::default())?;
    Ok(database)
}

/// Converts a pest error into a [`ParsingError`].
fn syntax_error(error: &PestError<Rule>, path: PathBuf) -> ParsingError {
    let (line, column) = match &error.line_col {
        LineColLocation::Pos(position) => *position,
        LineColLocation::Span(start, _) => *start,
    };
    ParsingError::Syntax {
        path,
        message: error.to_string(),
        position: (line, column),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pest::error::ErrorVariant;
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
        assert!(matches!(error, ParsingError::Syntax { .. }));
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
        database
            .parse_statement(constant_statement_pair(), 0, &ParsingConfig::default(), 0)
            .unwrap_err();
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
        let error = database
            .parse_file(nonexistent_path, &ParsingConfig::default())
            .unwrap_err();
        assert!(matches!(&error, ParsingError::Io { .. }));
    }

    #[test]
    fn parse_syntax_error() {
        let error = parse("$c a").unwrap_err();
        assert!(matches!(
            &error,
            ParsingError::Syntax {
                position: (1, 1),
                ..
            }
        ));
    }

    #[test]
    fn syntax_error_from_span() {
        let input = "$c x $.";
        let span = pest::Span::new(input, 0, 3).unwrap();
        let error = PestError::new_from_span(
            ErrorVariant::CustomError {
                message: "test error".to_owned(),
            },
            span,
        );
        let error = syntax_error(&error, PathBuf::from("main.mm"));
        assert!(matches!(
            &error,
            ParsingError::Syntax {
                position: (1, 1),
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
                database.identifiers.get_index_of("test").unwrap()
            ])
        );
    }

    #[test]
    fn too_long_including_chain() {
        let mut included_file = NamedTempFile::new().unwrap();
        included_file
            .write_all(&"$[ filename $]".to_owned().into_bytes())
            .unwrap();
        let mut database = Database::default();
        let error = database
            .include_file(
                included_file.path(),
                1,
                &ParsingConfig {
                    max_block_nesting: 1,
                    max_inclusion_depth: 1,
                },
            )
            .unwrap_err();
        assert_eq!(
            error,
            ParsingError::Syntax {
                path: included_file.path().to_path_buf(),
                position: (0, 14),
                message: String::from("maximal include depth of 1 exceeded")
            }
        );
    }

    #[test]
    fn too_deeply_nested_blocks() {
        let mut database = Database::default();
        let error = database
            .parse(
                "${ ${ $} $}",
                0,
                &ParsingConfig {
                    max_block_nesting: 1,
                    max_inclusion_depth: 1,
                },
            )
            .unwrap_err();
        assert_eq!(
            error,
            ParsingError::Syntax {
                path: PathBuf::from("main.mm"),
                position: (1, 4),
                message: String::from("maximal block nesting depth of 1 exceeded")
            }
        );
    }
}
