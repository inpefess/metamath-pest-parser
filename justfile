# Show available recipes
default:
    @just --list

# Format the code
fmt:
    cargo fmt --all

# Check with clippy on all targets
lint:
    cargo clippy --all-targets

# Run tests (including doctests) and show coverage
test:
    cargo test --doc
    cargo +nightly llvm-cov --branch --html --fail-under-lines 100 \
          --fail-under-regions 100 --fail-under-functions 100

# Build the documentation
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
    
# Run the count example on a file
example database="tests/resources/main.mm":
    cargo run --example counts -- {{database}}

# Everything CI would run
ci: fmt lint test doc
