# Kernel Statement of Record

`frisket-kernel` is `no_std`, integer-only, zero-dependency Rust translated directly to Lean 4 via
Charon + Aeneas (`scripts/proofs`). Every unit is an exact integer multiple of `1/3,657,600 in`
(`1 mm = 144,000`, `1 pt = 50,800`, `1 Tympan scene unit / CSS px = 38,100`, `1 OOXML twip = 2,540`,
`1 Google Slides EMU = 4`).

## Layer boundary

| Layer | Guarantee | Mechanism |
|---|---|---|
| **Proved (Lean 4)** | Byte-span partition & nesting (`syntax`), regular-tree & heading-step & typed-`@ref` soundness (`sema`), page margin bounds, block/line disjointness, table column fit, pagination (`keep_with_next`, `keep_together`, widow/orphan bounds, repeated headers), figure `38,100`-unit parity, no-upscale, aspect-ratio, slot-fit, figure-grid tiling, exact OOXML EMU/twip unit laws (`typeset`), slide slot fit & 2:3 optical slack (`slide`), UTF-16 `batchUpdate` replay equivalence, protected-newline safety, comment-anchor non-annihilation, descending disjoint hunks, protected Kix boundaries, styled insert bounds, non-clamping body & table-cell image slots, and chunked RPC ceilings (`patch`) — `38/38` claims | Charon + Aeneas over `crates/frisket-kernel` + `proofs/Audit.lean` (3 std axioms only) + `proofs/Calibrate.lean` |
| **Model-Checked (Alloy 6 & TLC)** | Multi-backend AST lowering & explicit kit-font preservation (`DocLowering.als`), slide grid algebra (`SlideGridAlgebra.als`), anchor alignment (`AnchorAlignment.als`), concurrent reviewer + agent sync & crash-retry idempotency (`LiveDocSync.tla`, `LiveSlideSync.tla`), fix-loop termination (`DocFixLoop.tla`) | `scripts/bounded` (`bounded.toml`) with mandatory non-vacuity probes and >= 2 failing mutants per model |
| **Enforced (Tauten 2.3)** | Pure library crates (`effects = []`), star dependency topology, `deny_panics = true`, complexity/SLOC budgets, locked persisted JSON wire schemas (`Report`, `PatchBundle`, `LiveSnapshot`) | `scripts/tauten-check` (`tauten.v2.toml`, `tauten-persisted.lock`) + `scripts/check_star.py` |
| **Tested** | Canonical `parse(fmt(ast)) == Ok(ast)` round-trip, `harfrust`/`skrifa` ink containment, `4×` rasterized PDF pixel audit, HTML clipboard & Apps Script bundle conformance fixtures | `cargo test --workspace --locked` |
| **Trusted** | `harfrust`/`skrifa` shaping, `pdf-writer`/`subsetter` stream encoding, Google Docs executing valid `batchUpdate`/`DocumentApp` ops per spec, PDF viewers, Lean/Aeneas/TLC/Alloy toolchains | Pinned versions (`Cargo.lock`, `deny.toml`, container SHA-256s) |
