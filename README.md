# Frisket

**A document typesetter for agents that says no rather than print something else.** Companion to
[Tympan](https://github.com/tympan-dev/tympan).

On a hand printing press, the *frisket* is the thin frame hinged directly to the *tympan*: it folds
over the sheet to hold margins clean, mask stray ink, and keep every impression in exact register.

Frisket is Turing-incomplete by design. A small kernel of yes/no checks and unit conversions is
proved in Lean 4; the line breaker, the pagination, the parser and the exporters are not proved.
[docs/spec/kernel.md](docs/spec/kernel.md) says which is which.

## What it does

Write clean, git-diffable **Strict Semantic Markdown** (CommonMark inline prose + TOML frontmatter +
typed `::: kind` blocks + embedded Tympan figures and raster assets), and compile to:

1. **PDF (documents and 16:9 slide decks)** — Tympan figures drawn in process as vectors,
   Knuth–Plass line breaking, balanced headings, one or two columns, displayed formulas with
   numbers, numbered tables, figures and theorems, references (`@cite:key`), and nine slide
   templates (including `metrics`). A layout that fails a check is reported with a code instead of
   written.
2. **`.docx` and `.pptx`** — deterministic ZIP + OOXML written in Rust, fonts named on every run,
   native Document Outline headings, colored service chips, 288 DPI PNG Tympan figures, editable
   slide cards and speaker notes, offline with no external tools.
3. **Google Docs and Google Slides updates** — UTF-16 diffing that refuses to remove the text an
   open comment is anchored to (`C001`) and image replacement by Object ID on slides, applied by
   `@OnlyCurrentDoc` Apps Script sidebars (`scripts/apps-script/`) or a local HTML clipboard
   workbench.
4. **HTML preview and a `.typ` emitter** — local visual inspection with copy buttons for changed
   parts, and Typst export (formulas are passed through as written, not translated from TeX).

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

The library crates declare no effects (`effects = []` in `tauten.v2.toml`) and no panics
(`deny_panics = true`), use no network (`deny.toml`), and stage crates do not depend on each other;
`scripts/gate` enforces this. `frisket-kernel` is `no_std`, integer-only, dependency-free Rust,
translated to Lean 4 by Charon + Aeneas, with 38 claims: each specifies one check or conversion
over a few integers. Three Alloy and three TLA+ models check the designs of lowering, slide grids
and live sync within bounds; they are not checks of the Rust code.

## Design

See [docs/rfcs/README.md](docs/rfcs/README.md) for the RFCs,
[docs/spec/grammar.ebnf](docs/spec/grammar.ebnf) for the grammar, and
[docs/spec/kernel.md](docs/spec/kernel.md) for what is proved, model-checked, tested, or none of
these.

## Install, Quickstart & Gate

Static Linux x86_64 musl binary (SHA-256 verified, zero runtime dependencies):

```console
$ curl -fsSL https://tympan.dev/install-frisket.sh | sh
$ frisket guide                                       # Strict Semantic Markdown manual (docs)
$ frisket guide slides                                # 16:9 slide deck manual
$ frisket guide blocks                                # every block and attribute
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
