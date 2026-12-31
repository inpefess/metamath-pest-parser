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

//! Error types for parsing and preprocessing Metamath databases.

use crate::grammar::Rule;
use pest::error::{Error as PestError, LineColLocation};
use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// An error that occurred while parsing or preprocessing a Metamath database.
#[derive(Error, Debug)]
pub enum ParsingError {
    /// A file could not be read.
    #[error("{path}: {source}")]
    Io {
        /// The file that could not be read.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// Recursion depth limits reached.
    #[error("{path}:{line}:{column}: {message}")]
    Recursion {
        /// A human-readable description of the error.
        message: String,
        /// The file in which the error occurred.
        path: PathBuf,
        /// The line and column at which the error occurred.
        line: usize,
        /// The line and column at which the error occurred.
        column: usize,
    },
    /// The input is not a syntactically valid Metamath database.
    #[error("{path}:{line}:{column}: {message}")]
    Syntax {
        /// A human-readable description of the syntax error.
        message: String,
        /// The file in which the error occurred.
        path: PathBuf,
        /// The line and column at which the error occurred.
        line: usize,
        /// The line and column at which the error occurred.
        column: usize,
    },
}

impl ParsingError {
    /// Constructs `ParsingError::Syntax` from `PestError`.
    #[must_use = "alternative constructor"]
    pub fn from_pest_error(error: &PestError<Rule>, path: PathBuf) -> ParsingError {
        let (line, column) = match &error.line_col {
            LineColLocation::Pos(position) => *position,
            LineColLocation::Span(start, _) => *start,
        };
        ParsingError::Syntax {
            path,
            message: error.to_string(),
            line,
            column,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pest::error::ErrorVariant;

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
        let error = ParsingError::from_pest_error(&error, PathBuf::from("main.mm"));
        assert!(matches!(
            &error,
            ParsingError::Syntax {
                line: 1,
                column: 1,
                ..
            }
        ));
    }
}
