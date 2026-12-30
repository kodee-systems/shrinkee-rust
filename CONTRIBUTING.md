# Contributing

Issues and pull requests are welcome.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo fmt` is the formatter and Clippy the linter. Every public item has a doc comment, and lines are at most
120 characters.
