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
use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// An error that occurred while parsing or preprocessing a Metamath database.
#[derive(Debug)]
pub enum ParsingError {
    /// A file could not be read.
    Io {
        /// The file that could not be read.
        path: PathBuf,
        /// The underlying I/O error.
        source: io::Error,
    },
    /// Recursion depth limits reached.
    Recursion {
        /// A human-readable description of the error.
        message: String,
        /// The file in which the error occurred.
        path: PathBuf,
        /// Byte range of the code raising the error.
        span: (usize, usize),
    },
    /// The input is not a syntactically valid Metamath database.
    Syntax {
        /// A human-readable description of the syntax error.
        message: String,
        /// The file in which the error occurred.
        path: PathBuf,
        /// The line and column at which the error occurred.
        position: (usize, usize),
    },
}

impl fmt::Display for ParsingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Syntax {
                message,
                path,
                position,
            } => {
                let (line, column) = position;
                write!(f, "{}:{line}:{column}: {message}", path.display())
            }
            Self::Recursion {
                message,
                path,
                span,
            } => {
                let (start, end) = span;
                write!(f, "{}:{start}:{end}: {message}", path.display())
            }
        }
    }
}

impl Error for ParsingError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Syntax { .. } | Self::Recursion { .. } => None,
        }
    }
}

impl PartialEq for ParsingError {
    fn eq(&self, other: &Self) -> bool {
        match (&self, other) {
            (
                ParsingError::Syntax {
                    message: message_one,
                    path: path_one,
                    position: position_one,
                },
                ParsingError::Syntax {
                    message: message_two,
                    path: path_two,
                    position: position_two,
                },
            )
            | (
                ParsingError::Recursion {
                    message: message_one,
                    path: path_one,
                    span: position_one,
                },
                ParsingError::Recursion {
                    message: message_two,
                    path: path_two,
                    span: position_two,
                },
            ) => {
                (message_one == message_two)
                    && (path_one == path_two)
                    && (position_one == position_two)
            }
            _ => false,
        }
    }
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
            position: (line, column),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pest::error::ErrorVariant;

    #[test]
    fn io_error_source() {
        let error = ParsingError::Io {
            path: PathBuf::from("missing.mm"),
            source: io::Error::other("not found"),
        };
        assert!(error.source().is_some());
        assert_eq!(error.to_string(), "missing.mm: not found");
    }

    #[test]
    fn syntax_error_display() {
        let error = ParsingError::Syntax {
            message: "expected $.".to_owned(),
            path: PathBuf::from("main.mm"),
            position: (1, 5),
        };
        assert_eq!(error.to_string(), "main.mm:1:5: expected $.");
        assert!(error.source().is_none());
    }

    #[test]
    fn compare_errors_with_different_messages() {
        assert_ne!(
            ParsingError::Syntax {
                message: String::from("one"),
                path: PathBuf::from("one"),
                position: (0, 1)
            },
            ParsingError::Syntax {
                message: String::from("two"),
                path: PathBuf::from("one"),
                position: (0, 1)
            }
        );
    }

    #[test]
    fn compare_errors_with_different_paths() {
        assert_ne!(
            ParsingError::Syntax {
                message: String::from("one"),
                path: PathBuf::from("one"),
                position: (0, 1)
            },
            ParsingError::Syntax {
                message: String::from("one"),
                path: PathBuf::from("two"),
                position: (0, 1)
            }
        );
    }

    #[test]
    fn compare_errors_of_different_types() {
        let syntax_error = ParsingError::Syntax {
            message: String::from("one"),
            path: PathBuf::from("one"),
            position: (0, 1),
        };
        assert_ne!(
            syntax_error,
            ParsingError::Io {
                path: PathBuf::from("one"),
                source: io::Error::other("test")
            }
        );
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
        let error = ParsingError::from_pest_error(&error, PathBuf::from("main.mm"));
        assert!(matches!(
            &error,
            ParsingError::Syntax {
                position: (1, 1),
                ..
            }
        ));
    }
}
