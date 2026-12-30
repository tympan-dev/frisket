# Contributing to Frisket

## Prerequisites

- Rust `1.98.0` (`rustfmt`, `clippy`)
- `cargo-deny`
- Python `3.11+`
- Docker images for refreshing formal records (not required for offline `scripts/gate`):
  - `ghcr.io/tauten-dev/tauten-cli:v2.2.0`
  - `ghcr.io/tauten-dev/tauten-lean:v2.2.0`
  - `tympan-bounded:v1`

## Local gate

```console
$ scripts/gate
```

`scripts/gate` runs offline: `cargo deny`, `cargo fmt`, `cargo clippy -D warnings`, workspace
tests, `scripts/tauten-check`, `scripts/proofs check`, `scripts/bounded check`,
`scripts/check_star.py`, and `scripts/rfc_frontmatter.py`.
