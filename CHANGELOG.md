# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog.

## [Unreleased]

## [1.3.1]

### Fixed

- **Typst output is checked like the others (`#86`):** `render -o doc.typ` wrote the file for a document
  whose layout or figure was refused, and exited 0. It now runs the same check as PDF, HTML and DOCX, in
  the command line and over MCP, and writes nothing on an error.

## [1.3.0]

What Frisket cannot set, it now refuses with a place and a way out, and what it measures is what it
draws. Some documents that passed before will fail: see Breaking.

### Breaking

- **Source text is no longer printed for what is not set (`#50`):** Footnotes, a stray `{#id}` line,
  a table row with more cells than its header (the extra cells were dropped), and references on
  slides are refused at their place (`S017`, `R005`). A `@sec:` reference to a heading without a
  number reads as the heading's title, not "Section 2", and theorems and lemmas are numbered in
  their titles.
- **An attribute that would be ignored is an error (`#54`):** An unknown key, a value of the wrong
  kind, a key given twice, an id on something nothing can refer to, attributes on a code fence or a
  heading, and text after `$$` were accepted and dropped. They are refused (`S015`, `S016`, `S007`),
  with the nearest accepted name. Every error has a place, and the text report prints it as
  `file:line:column`, with its fixes.
- **A dark theme on a document is refused (`#64`):** `theme = "dark"` was accepted and the page came
  out white. It is now an error that says what to write instead, as are the other frontmatter keys a
  document or a deck does not draw: `slide_size`, a `subtitle` without a `title` and `columns` above
  2 on a document; `page`, `columns`, `numbering` and `[meta]` on a deck.
- **A directive inside a table cell is refused (`#51`):** `| ::: figure ... |` printed the words of
  the directive. A directive in a cell, a list item, a heading or an indented line is now an error at
  its place (`S017`).
- **No content is left out and no slide comes out blank (`#53`):** A `title` slide without a title
  now takes the deck's `title` and `subtitle`, and a slide with nothing on it is refused (`L013`).
  A block that a slide template or a box would not draw (a list in a callout, prose on a `title`
  slide, a second figure on one side, a `card` in a document) was left out without a word; it is
  refused at its place (`R006`, `S010`). Speaker notes now keep their lists, and a card without a
  title no longer reads "Card".
- **A placed figure is judged at its placed size (`#52`):** Figures side by side could be set with 3 pt
  type and pass. The width a Tympan figure is placed at now goes to Tympan's check with the least type
  size of the medium, 6 pt in a document and 10.5 pt on a slide, and a figure under it is an error
  (`F006`) that names the width it needs. On a slide a figure may now grow to half as large again as
  it was drawn. Documents that passed may now fail.
- **A missing figure is an error (`#73`):** A `src` that was not there, no `src` at all, or a PNG that
  cannot be read drew an empty box and the run was `ok`. Each is refused (`F005`) at its place.
  `scene_width` and `scene_height`, which only sized such a box, are gone.

### Added

- **A guide that covers the language (`#55`):** `frisket guide blocks` lists every kind of block and
  attribute, and every example of the three guides is checked and rendered by a test. A checklist, a
  definition list or an unknown guide topic is answered with what to write instead. `~` in a title,
  caption or metric is a space, no longer printed, and a title slide's accent bar no longer crosses
  its title in PDF.
- **Displayed formulas are typeset (`#50`):** A `$$` block was printed as typewriter source. It is set
  as mathematics (the LaTeX subset of `tympan guide math`) in every output, with its number beside
  it; a formula that cannot be set is refused (`F004`), as is one wider than the column (`L014`).
- **Named tables (`#50`):** `::: table id { caption = "..." }` around a pipe table prints "Table n"
  above it and `@tbl:id` refers to it. It drew an empty box and dropped the table.
- **A list of references (`#50`):** The sources of `[cite]` are listed at the end of a document; the
  numbers `@cite:key` printed led nowhere.

### Changed

- **Tympan `v0.12.2` and Tauten `v2.10.0`:** The library and the checks run on them. Nothing in the
  output changes. Crates for randomness or a network are refused anywhere in the tree.

### Fixed

- **A chart with a data file can be embedded (`#81`):** A figure with `data = "readings.csv"` failed in
  every document. The file is read from beside the figure; over MCP it is passed in `files`.
- **HTML carries its fonts (`#65`):** A page without Inter on the reader's machine fell back to another
  face, and lines broke where nobody had checked. Each page and deck now holds subsets of the faces it
  was measured in, with their licences, and sets them without kerning or ligatures, as measured. A page
  is some 350 to 550 KB larger.
- **A heading goes over the page with its block:** A heading before a table or figure that did not fit
  stayed at the page's end and the run failed (`L004`). It now moves to the next page with the block.
- **No table edit is lost in a Docs patch (`#72`):** Where a live cell holds several paragraphs, an
  edit across their ends was left out of the patch and the run was `ok`. It is refused (`C003`) with
  its row and column and what to do.
- **Text is as wide as it was measured (`#62`):** An inline formula was printed over the next word, and
  text in a table cell could run into the next column or lose the space between words, because spaces
  and cell text were measured in other faces than they were drawn in. Table columns are now sized from
  the same measure, so they may differ a little.
- **A paragraph at a page's end is split (`#48`):** A paragraph that does not fit now leaves at least two
  lines on the page and carries at least two over, where it moved to the next page whole. A paragraph
  longer than a page runs over pages where it was an error. HTML, DOCX and Docs output keep it as one
  paragraph.
- **Nested lists nest (`#49`):** A second-level item was set as a paragraph beginning with a hyphen. An item
  indented by two spaces or more under another now nests in PDF, HTML, DOCX and PPTX, numbered or
  bulleted, and an indented line without a marker goes on with the item above it. Numbered lists on
  slides are numbered, and each numbered list in DOCX starts at 1. In a Google Docs patch the nesting
  is not yet carried.
- **A figure in a PDF is Tympan's picture (`#63`):** Dashed and dotted lines, round bends and the gap
  where one edge crosses another are no longer lost: Frisket draws every mark of the SVG Tympan writes,
  where it drew the figure with code of its own. Its words stay text that can be searched and copied.
  A mark that cannot be drawn exactly is an error, `F003`.

### Claims

- **The README and `docs/spec/kernel.md` claim what is so (`#47`):** "formally verified", "zero
  overfull lines", `batchUpdate` replay equivalence, table column fit, byte-span partition, optical
  hanging punctuation, ink containment and the PDF pixel audit are no longer claimed. The 38 proved
  claims are each about one function, listed with where its answer is used.

## [1.2.1]

### Changed

- **Tympan `v0.12.1`:** In embedded charts and timelines the gridlines can be seen over a shaded
  band.
- **Tauten `v2.5.0`:** The checks and the proofs run on it.

### Fixed

- **A replaced file keeps its permissions:** A document rendered over an earlier one stays as private
  or as open as that file was, where it took the default permissions.
- **Unit law in the text (`#43`):** The README and the notes said an inch is 4 EMU; it is 914,400.

## [1.2.0]

### Changed

- **Tauten `v2.4.0` (`#39`):** The shapes of the frontmatter and of the `frisket fix --format json`
  result are locked, and no file access is possible outside startup.
- **Line spacing in a Docs patch (`#39`):** `line_spacing_pct` is from 1 to 1000; a patch with
  another value is refused when it is read. The JSON is otherwise unchanged.
- **Tympan `v0.12.0` (`#39`):** Embedded figures with a `subtitle` have their full canvas, so they
  are a little higher; bar charts and panels under a title keep their gridlines over a band.
  Figures use what Tympan has added since `v0.10.0`.

### Fixed

- **Output is written whole or not at all (`#39`):** A render that failed part way could leave a cut
  file in place of the old one. The file is now written beside its target and moved into place.
- **Base64 files of the MCP `render` tool (`#39`):** Text that is cut off or has padding within was
  read as a shorter file; it is now refused.

## [1.1.1]

### Added

- **MCP `apps_script` tool & self-tested `frisket guide slides` (`#38`):** Added a 7th read-only `apps_script` tool to `frisket mcp` (`docs`/`slides`, `standalone`/`library`/`stub`) and expanded `GUIDE` / `GUIDE_SLIDES` with `@OnlyCurrentDoc` baseline export onboarding and a full runnable 16:9 deck example compiled & verified in `tests/guide.rs` ([#38](https://github.com/tympan-dev/frisket/issues/38)).
- **Frontmatter & inline span near-miss tried fixes (`#37`):** Unknown near-miss frontmatter keys (`slide_aspect`/`aspect` -> `slide_size`, `page_size`/`paper` -> `page`, `cols` -> `columns`) emit `S005` with exact key span and tried `Fix`; unknown `Inline::RoleSpan` attributes (`[text]{ role = blue }`) emit `K005` with tried fix (`role` -> `service`) ([#37](https://github.com/tympan-dev/frisket/issues/37)).

### Fixed

- **Heading leading space, double figure/subfigure prefixes, & Docs v2 structural alignment (`#36`):** Added canonical `format_heading_plain`, `format_figure_caption`, and `format_subfigure_caption` helpers in `frisket-model::layout` eliminating leading spaces on unnumbered headings in `reconcile` / `before`, `"Figure Figure\u{00A0}1:"` / `"((a))"` double-prefixes in Build-from-Empty, multi-line `TitleBanner` splits, and `docs_v2` eyebrow/caption/meta/callout alignment shifts ([#36](https://github.com/tympan-dev/frisket/issues/36)).
- **`fmt` `numbering` round-trip, `.typ` `numbering`, & deck-aware `frisket fix` (`#37`, `#38`):** `frisket fmt` now preserves `numbering = true|false`, `.typ` honors `frontmatter.numbering`, `frisket fix` dispatches `kind = "deck"` and fixes `S014` (`####` -> `###`), and `frisket reconcile --empty` refuses decks with a clear `.pptx` + `apps-script slides` hint ([#37](https://github.com/tympan-dev/frisket/issues/37), [#38](https://github.com/tympan-dev/frisket/issues/38)).

## [1.1.0]

### Added

- **Apps Script v2 & Rich Multi-Tab Google Docs/Slides Live Sync (`#30`–`#35`):** Proved 6 new patch-kernel predicates in Lean 4 (**38/38 claims, 38 mutants killed, 0 failures**), calibrated multi-tab/preflight Alloy 6 & TLA+ specs, added one-click `baseline.json` export in `docs-sidebar.gs` and `slides-sidebar.gs`, Build-from-Empty Docs API v2 (`reconcile --empty` / `render -o out.gdoc.json`), OOXML SHA-256 asset tags, `frisket apps-script <docs|slides> --mode standalone|library|stub`, and a Node/V8 mock-API test harness in `scripts/gate`.

## [1.0.0]

### Added

- **Side-by-side `::: figure-grid` & KPI `metrics` slide template:** Certified `figure_grid_fit_ok` & `figure_slot_fit_ok` (32/32 Lean 4 claims), pure-Rust `.docx` Google Docs exporter with explicit kit fonts (`Plus Jakarta Sans`, `Inter`, `Source Serif 4`, `JetBrains Mono`), and stateless stdio `frisket mcp`.

## [0.6.0]

### Added

- **Foundational kernel, LL(2) EBNF parser, and pure star workspace (`0.1.0`–`0.2.0`):**
  - `frisket-kernel` (`no_std`, dependency-free, exact `1 in = 3,657,600 sub = 914,400 EMU` integer law) with **26/26 Lean 4 claims proved** (`26` perturbations killed, `0` failures, `0` custom axioms) and **3 Alloy + 3 TLA+** calibrated bounded formal models (`spec/{DocumentIR,SlideGridAlgebra,AnchorAlignment}.als`, `spec/{DocFixLoop,LiveSlideSync,DocBridge}.tla`).
  - Zero-panic, zero-ratchet-debt Tauten `v2.1.0` governance (`deny_panics = true`, `effects = []` across all 12 library crates, `STAR ok: 11 crates`).
  - Strict Semantic Markdown parser (`frisket-source`) with TOML frontmatter, typed `::: kind` containers, Knuth–Plass line breaking, penalty pagination, HarfRust table solver, and native checked PDF & HTML export (`#1`–`#14`, `#20`).
- **In-process Tympan vector embedding, editorial typography, and HTML Diff-Hunk Workbench (`0.3.0`):**
  - Direct in-process `tympan_engine::run_drawing` vector PDF rendering (`draw_tympan.rs`) + 3× `Bare::Png` inline base64 HTML embedding + `F003` diagnostic propagation, sharing fonts via `tympan_kit::builtin_file` (`#15`, `#16`, `#24`, `#25`).
  - Balanced ragged-right headings, OFL `SourceSerif4` editorial kit, `frisket check --before`, bounded tried-fix loop (`frisket fix`), self-tested `frisket guide [slides]`, and responsive HTML Diff-Hunk Clipboard Workbench.
- **Swiss 16:9 Slide Decks & Pure-Rust `.pptx` (`0.4.0`):**
  - Deck grammar (`::: slide`, `::: slot`, `::: card`, `::: card-grid`, `::: notes`, `theme`, `slide_size`), 8 Swiss 16:9 templates (`title`, `section`, `statement`, `split`, `three-card`, `grid-2x2`, `table`, `figure`), Müller-Brockmann peer-card harmonization, `2:3` optical slack (`Proofs/Slide.lean`), APCA dark theme, and 3 showcase decks (`gallery/decks/`) (`#26`, `#27`, `#28`).
  - Pure-Rust `frisket-export-pptx` emitting deterministic ZIP + DrawingML in exact `sub / 4` EMUs with native editable cards, tables, 3× PNGs, and Speaker Notes.
- **Comment-safe Google Docs & Slides live sync (`0.5.0`):**
  - Kernel-checked UTF-16 sub-paragraph diffing (`C001`/`C003`) and Object-ID Slides reconciler (`ReplaceImageBlob`, `C002`) proved in `Proofs/Patch.lean`, `frisket-export-gslides`, `frisket reconcile` CLI, and ready-to-paste `@OnlyCurrentDoc` Apps Script sidebars (`scripts/apps-script/{docs-sidebar.gs,slides-sidebar.gs}`) (`#17`, `#18`, `#19`, `#21`, `#22`, `#29`).
- **2-column academic PDF & deterministic `.typ` emitter (`0.6.0`):**
  - Two-column academic PDF flow (linearizing cleanly to 1-col HTML/Docs), numbered math (`$$ {#eq:id}`), `[cite]` bibliography (`@cite:key`), optical hanging punctuation, and `frisket render -o out.typ` Typst export.
