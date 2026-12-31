# Frisket

**A formally verified document typesetter for agents.** Companion to
[Tympan](https://github.com/tympan-dev/tympan).

On a hand printing press, the *frisket* is the thin frame hinged directly to the *tympan*: it folds
over the sheet to hold margins clean, mask stray ink, and keep every impression in exact register.

**Frisket is Turing-incomplete by design, typographically complete over the Boxes-and-Glue and
Integer Grid calculi, and translation-validated by a Lean-4 proved page and patch kernel.**

## What it does

Write clean, git-diffable **Strict Semantic Markdown** (CommonMark inline prose + TOML frontmatter +
typed `::: kind` blocks + embedded Tympan figures and raster assets), and compile to:

1. **Native checked PDF (Docs & 16:9 Slide Decks)** — in-process vector Tympan figures,
   deterministic Knuth–Plass line breaking, balanced ragged-right headings, penalty pagination,
   2-column academic flow with numbered math (`$$ {#eq:id}`), bibliography (`@cite:key`), optical
   hanging punctuation, 9 Swiss 16:9 slide templates (including KPI `metrics`), and a Lean-4 proof
   of zero overfull lines, exact figure scaling/aspect/grid parity, and `2:3` optical vertical
   slack (`38/38` Lean 4 kernel claims proved, `0` panics, `0` unsafe).
2. **Pure-Rust `.docx` Documents & `.pptx` Slide Decks** — deterministic ZIP + OOXML WordprocessingML
   & DrawingML in exact `sub / 4` EMUs and `sub / 2540` twips, explicit `<w:rFonts>` on every run
   (`Plus Jakarta Sans`, `Inter`, `Source Serif 4`, `JetBrains Mono` — zero `Arial` fallback in
   Google Docs), native Document Outline headings, colored service chips, proportional Pageless
   tables, 288 DPI 3× PNG Tympan figures, native editable slide cards, and Speaker Notes — 100%
   offline with zero network or external CLI dependencies.
3. **Comment-safe Google Docs & Google Slides** — sub-paragraph UTF-16 diffing (`C001`/`C003`) and
   Object-ID slide reconciliation (`ReplaceImageBlob`, `C002`), verified by a Lean-4 patch &
   comment-survival kernel (`Proofs/Patch.lean`), driven via `@OnlyCurrentDoc` hybrid Apps Script
   sidebars (`scripts/apps-script/`) or a local HTML Diff-Hunk Clipboard Workbench.
4. **Calibrated HTML preview & deterministic `.typ` emitter** — instant local visual inspection
   with diff-hunk copy buttons, 16:9 slide decks, and clean `.typ` Typst export.

## Exact unit law

Every backend (PDF, Tympan figures, HTML, ISO A4 mm, OOXML `.docx`, `.pptx`, Google Docs, and
Google Slides EMUs) shares one exact integer sub-unit (**`1 in = 3,657,600` sub-units = `914,400 EMU`**):
- `1 mm` = **`144,000`** sub-units (A4 `210 × 297 mm` exact!)
- `1 pt` (`1/72 in`) = **`50,800`** sub-units
- `1 CSS px` / `1 Tympan scene unit` (`1/96 in`, `0.75 pt`) = **`38,100`** sub-units
- `1 OOXML twip` (`1/1440 in`) = **`2,540`** sub-units
- `1 Google Slides / PPTX EMU` (`1/914,400 in`) = **`4`** sub-units

Tympan's built-in `Inter 14` box text equals **`10.5 pt`** body prose to `0.00 pt`, and `Inter 12`
notes equal **`9.0 pt`** captions and table metadata.

## Crates

```text
frisket (CLI) ─▶ frisket-engine ─▶ frisket-source ─────────┐
                                ├▶ frisket-kit ────────────┤
                                ├▶ frisket-layout ─────────┤
                                ├▶ frisket-diff ───────────┤
                                ├▶ frisket-export-pdf ─────┼─▶ frisket-model ─▶ frisket-kernel
                                ├▶ frisket-export-docx ────┤                         ▲
                                ├▶ frisket-export-pptx ────┤    (stage crates) ──────┘
                                ├▶ frisket-export-gdocs ───┤
                                ├▶ frisket-export-gslides ─┤
                                └▶ frisket-export-html ────┘
```

All 13 library crates are pure (`effects = []` in `tauten.v2.toml`), offline (`deny.toml`),
panic-free (`deny_panics = true`, zero ratchet debt), and never depend on sibling stage crates
(`allowed_deps`). `frisket-kernel` is `no_std`, integer-only, and dependency-free Rust
translated to Lean 4 via Charon + Aeneas (`38/38` claims proved, `3` Alloy + `3` TLA+ bounded
models calibrated).

## Design

See [docs/rfcs/README.md](docs/rfcs/README.md) for all ten accepted RFCs (`implementation: complete`),
[docs/spec/grammar.ebnf](docs/spec/grammar.ebnf) for the formal LL(2) EBNF grammar, and
[docs/spec/kernel.md](docs/spec/kernel.md) for the proved / model-checked / tested / trusted
statement of record.

## Install, Quickstart & Gate

Static Linux x86_64 musl binary (SHA-256 verified, zero runtime dependencies):

```console
$ curl -fsSL https://tympan.dev/install-frisket.sh | sh
$ frisket guide                                       # Strict Semantic Markdown manual (docs)
$ frisket guide slides                                # 16:9 slide deck manual
$ frisket render doc.md -o out.pdf                    # or .docx, .pptx, .html, .typ, .gdoc.json
$ frisket apps-script docs --mode standalone -o ./gas # @OnlyCurrentDoc sidebar (baseline.json export + patch apply)
$ frisket reconcile doc.md --snapshot baseline.json -o patch.json
$ frisket mcp                                         # stateless stdio JSON-RPC 2.0 MCP server for agents
```

Build & verify from source (Linux x86_64, Rust 1.98.0):

```console
$ scripts/gate
```

Licence: [MIT](LICENSE).
