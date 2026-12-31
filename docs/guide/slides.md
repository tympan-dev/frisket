# Frisket Slides Guide (`kind = "deck"`, 16:9)

Frisket snaps every card and figure to a 12-column grid and writes 16:9 PDF, HTML and editable
`.pptx` (for Google Slides).

## Canvas and templates

- `slide_size = "gslides"` (also `"16:9"`, `720x405 pt`) or `"widescreen"` (`960x540 pt`)
- `theme = "light"` (default) or `"dark"`
- `template`: `title` (the first slide's default), `section`, `statement`, `split` (the others'),
  `three-card`, `grid-2x2`, `metrics`, `table`, `figure`

What each draws, and nothing else (anything more is an error):

| Template | Draws |
| --- | --- |
| `title`, `section`, `statement` | `title`, `subtitle`, `kicker`; a `title` slide without a title takes the deck's |
| `split` | two sides (`::: slot`), each paragraphs and lists, or one figure or table |
| `three-card`, `grid-2x2`, `metrics` | `::: card` blocks, optionally in `::: card-grid` |
| `table` | one pipe table |
| `figure` | one figure |

Every template draws the slide's title and keeps `::: notes`. A slide with nothing on it is refused.
Slides number nothing, so `@...` references and `$$` formulas are for documents.

## A deck

````frisket
+++
title = "Tide station review"
subtitle = "Hourly readings, one month in"
kit = "executive"
kind = "deck"
slide_size = "16:9"
theme = "light"
+++

::: slide cover { template = title }
::: notes
Open with the month of readings.
:::
:::

::: slide part { template = section, title = "What changed", subtitle = "Two logs side by side", kicker = "Part one" }
:::

::: slide claim { template = statement, title = "An hourly reading catches the surge", kicker = "Finding" }
:::

::: slide sides { template = split, title = "Old and new" }
::: slot
- Read twice a day.
- Signed on paper.
:::
::: slot
::: figure { src = "figures/route.toml", caption = "The new path" }
:::
:::

::: slide kpis { template = metrics, title = "One month" }
::: card { role = blue, metric = "720", title = "Readings" }
One each hour.
:::
::: card { role = jade, metric = "5~min", title = "Delay" }
Down from 12~h.
:::
::: card { role = iris, metric = "0", title = "Gaps" }
None found.
:::
:::

::: slide three { template = three-card, title = "Next" }
::: card-grid
::: card { title = "Relay" }
A second path inland.
:::
::: card { title = "Power" }
A larger cell.
:::
::: card { title = "Log" }
Kept on paper.
:::
:::
:::

::: slide four { template = grid-2x2, title = "Risks" }
::: card { title = "Ice" }
Freezes the float.
:::
::: card { title = "Weed" }
Fouls the well.
:::
::: card { title = "Salt" }
Corrodes the relay.
:::
::: card { title = "Gulls" }
Sit on the mast.
:::
:::

::: slide numbers { template = table, title = "Readings" }
| Week | Readings | Gaps |
| --- | ---: | ---: |
| 1 | 168 | 0 |
| 2 | 168 | 0 |
:::

::: slide picture { template = figure, title = "The path" }
::: figure { src = "figures/route.toml", caption = "From gauge to chart" }
:::
````

## Widescreen, dark

````frisket
+++
title = "Night watch"
kit = "executive"
kind = "deck"
slide_size = "widescreen"
theme = "dark"
+++

::: slide cover {}
:::
````

## Google Slides Live Sync (Zero-Network `@OnlyCurrentDoc`)

1. First upload: `frisket render deck.md -o deck.pptx`, then Google Slides `File > Import slides`
2. Generate the sidebar: `frisket apps-script slides --mode standalone -o ./gas` (or `--mode stub --library-id <ID>`)
3. Update: in the sidebar click **Download baseline.json**, then run `frisket reconcile deck.md --snapshot slide-baseline.json -o patch.json`
