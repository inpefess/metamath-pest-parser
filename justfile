# Show available recipes
default:
    @just --list

# Check code formatting
fmt:
    cargo fmt --all --check

# Check with clippy on all targets
lint:
    cargo clippy --all-targets

# Run tests (including doctests) and generate coverage report
test:
    cargo test --doc
    cargo +nightly llvm-cov --branch --html --all-targets \
        --fail-under-lines 100 --fail-under-regions 100 \
        --fail-under-functions 100

# Build the documentation
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps

# Everything CI would run
ci: fmt lint test doc
