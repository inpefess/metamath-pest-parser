# How to contribute

This project uses Codeberg pull requests for code contributions.
[Here](https://docs.codeberg.org/collaborating/pull-requests-and-git-flow/)
there is more information on a typical workflow.

Install [Rust](https://rust-lang.org/tools/install/), it should
normally install [cargo](https://doc.rust-lang.org/cargo/) as well.

Install development dependencies and check the feature branch:

```sh
cargo install just cargo-llvm-cov
just ci
```

Fix any warnings (including code and docstrings formatting, linting,
and testing) and update copyright message in headers of the files
modified before creating a
[pull-request](https://codeberg.org/inpefess/metamath-pest-parser/pulls).
