# Contributing to Frisket

Thank you for your interest! We're not accepting pull requests for now. Bug reports and ideas are
very welcome as issues.

## Prerequisites

- Rust `1.98.0` (`rustfmt`, `clippy`)
- `cargo-deny`
- Python `3.11+`
- Docker images for refreshing formal records (not required for offline `scripts/gate`):
  - `ghcr.io/tauten-dev/tauten-cli:v2.10.0`
  - `ghcr.io/tauten-dev/tauten-lean:v2.10.0`
  - `tympan-bounded:v1`

## Local gate

```console
$ scripts/gate
```

`scripts/gate` runs offline: `cargo deny`, `cargo fmt`, `cargo clippy -D warnings`, workspace
tests, `scripts/tauten-check`, `scripts/proofs check`, `scripts/bounded check`, and `scripts/rfc_frontmatter.py`.
