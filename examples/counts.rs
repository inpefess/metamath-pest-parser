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

//! Counts the outermost scope statements of a Metamath database.
use metamath_pest_parser::parser::parse;
use std::{env, fs};
use tracing::{error, info};
use tracing_subscriber::fmt;

/// Parses the database specified on the command line and prints the number of /// its outermost scope statements to standard output.
fn main() {
    fmt::init();
    let path = env::args_os()
        .nth(1)
        .expect("pass a path to a Metamath database as a first argument");
    let input =
        fs::read_to_string(&path).unwrap_or_else(|_| panic!("cannot read {}", path.display()));
    match parse(&input) {
        Ok(mut database) => match database.preprocess() {
            Ok(()) => {
                let outermost_statements_count = database.statements.len();
                info!("{outermost_statements_count} outermost statements");
            }
            Err(error) => error!("{error}"),
        },
        Err(error) => error!("{error}"),
    }
}
