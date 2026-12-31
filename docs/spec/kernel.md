# Kernel Statement of Record

`frisket-kernel` is `no_std`, integer-only, zero-dependency Rust translated directly to Lean 4 via
Charon + Aeneas (`scripts/proofs`). Every unit is an exact integer multiple of `1/3,657,600 in`
(`1 mm = 144,000`, `1 pt = 50,800`, `1 Tympan scene unit / CSS px = 38,100`, `1 OOXML twip = 2,540`,
`1 Google Slides EMU = 4`).

## Proved (Lean 4)

38 claims (`proofs/claims.json`, audited to Lean's three standard axioms, calibrated by
`proofs/Calibrate.lean`). Each is a statement about **one** function over a few integers or flags:
the function returns a value, or says yes exactly when an arithmetic condition holds. No theorem
speaks of a list of lines, a page, a document, a file that was written, or a sequence of patch
operations. A theorem therefore guarantees something about output only as far as the compiler asks
the function and acts on the answer, which is the last column and is not proved.

| Functions | The theorem says | Asked by the compiler |
|---|---|---|
| `pt_to_sub`, `mm_to_sub` | exact multiple in range, saturated outside | layout and kits |
| `scene_to_sub`, `twip_to_sub`, `emu_to_sub` | the same | not asked |
| `span_well_formed` | `lo <= hi <= len` | only inside `spans_ordered` (`S099`), which is not proved |
| `heading_step_ok` | level 1 to 3, at most one deeper than the last, 1 first | heading order |
| `containment_ok` | only: a figure grid holds figures alone, and a table cell holds no heading | nesting |
| `coord_in_range`, `rect_ordered` | coordinates in range, sides ordered | inside other checks |
| `rect_in_bounds` | one rectangle inside another | documents, each block (`L001`) |
| `vertical_gap_ok` | one rectangle ends above the next | documents, each block against the one before it on the page (`L002`) |
| `pagination_keep_next_ok` | page numbers do not go back, and are equal under keep-with-next | documents (`L004`) |
| `widow_orphan_ok` | two line counts reach two minimums | where a paragraph is split between columns and pages: two lines stay and two follow |
| `line_fits_measure` | `0 <= width <= measure` | body paragraphs and list items (`L001`) and code lines (`L007`); not callouts, table cells or slide text |
| `dpi_ok`, `figure_no_upscale_ok`, `figure_aspect_ok`, `figure_slot_fit_ok` | resolution, scale, aspect and slot arithmetic | raster figures (`F002`, `F003`) |
| `figure_parity_ok` | `placed = scene * 38,100` | not asked |
| `figure_grid_fit_ok` | 2 to 4 cells and their gutters fit the measure | figure grids |
| `ooxml_emu_exact_ok`, `ooxml_twip_ok` | a sub-unit value matches an EMU or twip value | not asked |
| `slide_slot_fits` | a width and height fit a rectangle | slide text, tables and cards (`L010`) |
| `slide_rects_disjoint` | two rectangles are a gutter apart | slide elements (`L011`) |
| `slide_type_size_ok` | a size reaches the floor for its role | slide type sizes (`L012`) |
| `optical_slack_top`, `optical_slack_2_3_ok` | the top gets two fifths of the slack, rounded | placement uses the first; the second's answer is ignored |
| `utf16_delete_safe` | a delete range is non-empty and before the last newline | patches (`C003`) |
| `comment_anchor_survives` | a delete range does not cover a whole anchor | patches (`C001`) |
| `patch_length_delta_ok` | `old - deleted + inserted = new` | patches (`C004`) |
| `descending_hunks_disjoint`, `protected_boundary_safe`, `styled_span_in_insert_ok` | ranges are ordered, miss a boundary index, or lie inside an insertion | Google Docs patches |
| `image_body_slot_safe`, `image_table_cell_slot_safe`, `chunk_window_ok` | indices and sizes are in range | image uploads |
| `slide_object_patch_safe` | a slide object may be updated or deleted given five flags | Slides patches |

**Not proved**, though the kernel holds them: `table_columns_fit` (asked for `L003`),
`spans_ordered` (`S099`) and `heading_levels_valid` (not asked).

## Model-checked (Alloy 6 and TLC)

Bounded models of the **design**, not of the Rust code: AST lowering and kit fonts
(`DocLowering.als`), slide grid algebra (`SlideGridAlgebra.als`), anchor alignment
(`AnchorAlignment.als`), concurrent reviewer and agent sync with crash retry (`LiveDocSync.tla`,
`LiveSlideSync.tla`) and fix-loop termination (`DocFixLoop.tla`). Each has a non-vacuity probe and
at least two mutants that fail. `scripts/gate` checks that the recorded result (`bounded.json`) is
current; `scripts/bounded run` runs the models.

## Enforced (Tauten 2.10)

No effects in library crates, the dependency star, `deny_panics`, complexity and size budgets, and
locked persisted JSON schemas (`Report`, `PatchBundle`, `LiveSnapshot`): `scripts/tauten-check`,
`tauten.v2.toml`, `tauten-persisted.lock`.

## Tested

`cargo test --workspace --locked`: refusals and their places, every guide example checked and
rendered to the same bytes twice, formatting a second time changing nothing on those examples,
Tympan figures embedded as vector paths, every mark of each gallery figure on a PDF page compared
with Tympan's SVG, the type size of placed figures (`F006`, decided by Tympan's proved
`print_size_holds`), the advances of prose and table runs in a PDF against their measured widths, two-column, citation and Typst output, reconcile against
snapshots with comments, and the clipboard HTML and Apps Script bundles.

## Neither proved nor tested

- That no line of a finished page overflows its measure. Only the checks in the table above run,
  and glyph ink is not compared with the measured advance by any test.
- That a rendered page looks right: no test rasterises a PDF and compares pixels.
- That replaying a patch in Google Docs or Slides gives the intended document.

## Trusted

`harfrust` and `skrifa` shaping, `pdf-writer` and `subsetter` encoding, Google executing the
`batchUpdate` and `DocumentApp` operations as documented, PDF viewers, and the Lean, Aeneas, TLC and
Alloy toolchains (pinned in `Cargo.lock`, `deny.toml` and by container digest).
