# Frisket Guide (`frisket-mark/1`)

Write strict Markdown: prose, `::: kind` blocks and a `+++` TOML frontmatter. The kit owns fonts,
colours and spacing. Nothing written is dropped or printed as source: what Frisket does not set is
an error with `file:line:column`, often with a fix. Every attribute is in `frisket guide blocks`,
slides are in `frisket guide slides`.

## A document

````frisket
+++
title = "A night at the tide station"
subtitle = "Moving the gauge readings to hourly uploads"
kit = "frisket"          # "frisket" (Inter) | "executive" (Plus Jakarta Sans) | "editorial" (Source Serif 4)
page = "letter"          # "letter" | "a4" | "pageless" (Google Docs) | "wide"
kind = "rfc"             # printed above the title; "paper" also numbers the sections
numbering = false

[meta]
author = "Harbour office"
status = "In review"
+++

# Today {#today}

The keeper reads the gauge at 06:00 and 18:00. @fig:route shows the new path, and @sec:today is
what it replaces, with **bold**, *italic*, `code`, 30~cm, [buoy-7]{ service = iris } and
[Trial]{ badge = jade }.

::: callout { role = decision, title = "In short" }
Readings go up every hour; the paper log stays.
:::

::: figure route { src = "figures/route.toml", caption = "From gauge to chart" }

| Reading | Today | Proposed |
| --- | ---: | ---: |
| Per day | 2 | 24 |
| Delay | 12~h | 5~min |

## Steps

1. Fit the sensor.
2. Run both logs for a month.

- The keeper still signs the log.
````

````toml figures/route.toml
[figure]
areas = "gauge relay chart"
[box.gauge]
label = "Gauge"
[box.relay]
label = "Relay"
[box.chart]
label = "Chart"
[[edge]]
from = "gauge"
to = "relay"
[[edge]]
from = "relay"
to = "chart"
````

## Text

`**bold**`, `*italic*`, `` `code` ``, `[words](https://example.org)`, `~` (a space that
does not break), `\*` (a literal mark). `$x^2$` inside a line is kept as written, in the
code face; a `$$` block is typeset. `# `, `## `, `### ` head sections; `- ` and `1. ` make
lists, and an item indented two spaces more nests under the one above; `| a | b |` with a `| --- |` row makes a table. A literal `[` is written `\[`.

References are `@sec:id`, `@fig:id`, `@tbl:id`, `@eq:id`, `@thm:id` and `@cite:key`. A section
reference reads "Section 2" where headings are numbered and the heading's title where they are not.

## Not set: write this instead

| You wrote | Write |
| --- | --- |
| a footnote `[^one]` | the note in parentheses, or `@cite:key` with `[cite]` |
| a checklist `- [ ] item` | `- To do: item`, or a table with a status badge |
| a definition list `Term` / `: meaning` | `**Term.** meaning`, or a two-column table |
| raw HTML, a tab, `####` | a `:::` block, spaces, `###` |
| `::: figure` inside a table cell | `::: figure-grid` |
| a list or table inside a callout | put it after the callout |

## Google Docs Live Sync (Zero-Network `@OnlyCurrentDoc`)

Frisket is offline: it never calls Google APIs. Snapshot export and comment-safe patching run inside
Google Docs through an `@OnlyCurrentDoc` sidebar:

1. Generate the sidebar: `frisket apps-script docs --mode standalone -o ./gas` (or `--mode stub --library-id <ID>`)
2. Fill a blank Doc: `frisket reconcile doc.md --empty [--tab <id>] -o patch.json` (or `frisket render doc.md -o out.gdoc.json`)
3. Update a Doc: in the sidebar click **Download baseline.json**, then run `frisket reconcile doc.md --snapshot baseline.json [--tab <id-or-title>] -o patch.json`

## Commands

- `frisket check doc.md [--before old.md] [--format json|text]`  syntax, references, kit and page layout
- `frisket fix doc.md [--in-place]`                             apply fixes that were tried
- `frisket fmt doc.md [--check]`                                canonical formatter
- `frisket render doc.md -o out.pdf|out.docx|out.pptx|out.html|out.typ|out.gdoc.json`
- `frisket reconcile doc.md (--snapshot baseline.json | --empty) [--tab <id>] -o patch.json`
- `frisket apps-script <docs|slides> [--mode standalone|library|stub] [-o dir]`
- `frisket mcp`                                                 stdio JSON-RPC 2.0 MCP server
- `frisket guide [slides|blocks]`                               these manuals
