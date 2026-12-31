# Frisket blocks: every kind and attribute

A block is `::: kind [id] { key = value, ... }`; strings are quoted. A key, a value or an id that
would have no effect is an error. Only theorems, lemmas, figures, figure grids, tables and slides
take an id (headings and `$$` take `{#id}`).

| Kind | Attributes | Holds |
| --- | --- | --- |
| `callout`, `decision`, `proof` | `title`, `role` | paragraphs |
| `theorem`, `lemma` | `title`, `role`; takes an id | paragraphs |
| `figure`, `asset` | `src`, `caption`, `scale` 1–4, `frame` `none`/`hairline`/`mat`, `scene_width`, `scene_height` | nothing: one line |
| `figure-grid` | `caption`; takes an id | 1 to 4 figures |
| `table` | `caption`; takes an id | one pipe table |
| `divider` | none | nothing |
| `slide` | `template`, `title`, `subtitle`, `kicker` | see `frisket guide slides` |
| `slot` | none | one side of a `split` slide |
| `card` | `role`, `metric`, `title` | paragraphs and lists, on a card slide |
| `card-grid` | none | `card` blocks |
| `notes` | none | speaker notes of a slide |
| `[words]{...}` | one of `badge`, `service`, `code`, `chip` | |
| code fence | none | a language word after the backticks |

Roles are `blue`, `jade`, `iris`, `orange`, `red`, `green`, `pink`, `cyan`, `slate`, and for boxes
`note`, `decision`, `warning`, `risk`, `tip`.

## Boxes, formulas, tables and sources

A theorem or lemma is numbered. `$$` lines hold a displayed formula in the LaTeX subset of
`tympan guide math`; `{#id}` numbers it. `[cite]` entries are listed at the end.

````frisket
+++
title = "Cooling of a kettle"
kit = "editorial"
kind = "paper"
numbering = true         # also the default for a paper

[cite]
urn = "Notes on Urns and Their Heat, 1901."
+++

# Law {#law}

A kettle cools toward the room @cite:urn, as @eq:cooling states and @thm:falls bounds. 

$$ {#cooling}
T(t) = T_r + (T_0 - T_r)\, e^{-kt}
$$

::: theorem falls { title = "Monotone", role = iris }
The temperature never rises.
:::

::: lemma slows { title = "Slowing", role = cyan }
It falls more slowly as it nears the room, by @thm:falls.
:::

::: proof { title = "Proof", role = slate }
Differentiate @eq:cooling.
:::

::: decision { title = "Chosen", role = jade }
Measure every minute.
:::

::: callout { role = warning, title = "Hot" }
Handle the urn with cloth.
:::

```rust
fn done(t: f64) -> bool { t < 40.0 }
```

::: divider

See @tbl:pots and @sec:law.

::: table pots { caption = "Pots measured" }

| Pot | Litres |
| --- | ---: |
| Small | 1.0 |
| Large | 2.5 |

:::
````

## Figures

`src` names a Tympan figure (`.toml`) or a PNG, beside the document. `scale` is the PNG's pixels per
unit (at least 144 dpi as placed); `frame` borders it. `scene_width` and `scene_height` (in units of
1/96 inch) hold the room of a picture that is not there yet.

````frisket
+++
title = "Harbour pictures"
+++

# Pictures

@fig:screen, @fig:later and @fig:pair.

::: figure screen { src = "screens/queue.png", caption = "The queue screen", scale = 2, frame = hairline, scene_width = 400, scene_height = 200 }

::: asset later { src = "screens/later.png", caption = "Still to be drawn", scene_width = 400, scene_height = 120, scale = 1, frame = none }

::: figure-grid pair { caption = "Before and after" }

::: figure { src = "figures/route.toml", caption = "Before" }

::: figure { src = "screens/queue.png", caption = "After", frame = mat }

:::
````

## Two columns

````frisket
+++
title = "Two columns"
columns = 2              # 1 or 2
+++

# Left

A short column.
````
