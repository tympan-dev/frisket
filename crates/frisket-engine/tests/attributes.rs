//! Every attribute in every place either changes what is set or is refused where it is written
//! (`#54`), and every error says where it is.

mod common;

use common::{assets, deck, doc, outcome};
use frisket_engine::check_source;
use frisket_source::schema::{PLACES, Place};

/// A value for each key, and the attributes that have to stand beside it.
fn sample(key: &str) -> (&'static str, &'static str) {
    match key {
        "title" => ("\"Changed heading\"", ""),
        "role" => ("jade", ""),
        "caption" => ("\"A caption\"", ""),
        "src" => ("\"b.png\"", ""),
        "scale" => ("3", ""),
        "frame" => ("mat", ""),
        "scene_width" => ("300", ""),
        "scene_height" => ("300", "scene_width = 300"),
        "template" => ("section", "title = \"T\""),
        "subtitle" => ("\"A subtitle\"", ""),
        "kicker" => ("\"A kicker\"", ""),
        "metric" => ("\"42\"", ""),
        "badge" | "service" | "code" | "chip" => ("jade", ""),
        other => panic!("give `{other}` a sample value in this test"),
    }
}

/// A whole source with `attrs` written in `place`.
fn source(place: &Place, key: &str, attrs: &str) -> String {
    // The placeholder size applies to a figure whose file is not given.
    let file = if key.starts_with("scene_") {
        "none.png"
    } else {
        "a.png"
    };
    match place.name {
        "callout" | "theorem" | "lemma" | "proof" | "decision" => doc(&format!(
            "::: {} {{ {attrs} }}\nBody text.\n:::\n",
            place.name
        )),
        "figure-grid" => doc(&format!(
            "::: figure-grid {{ {attrs} }}\n::: figure {{ src = \"a.png\" }}\n::: figure {{ src = \"a.png\" }}\n:::\n"
        )),
        "slide" => deck(&format!("::: slide one {{ {attrs} }}\n:::\n")),
        "slot" | "card-grid" => deck(&format!(
            "::: slide one {{ title = \"T\" }}\n::: {} {{ {attrs} }}\nText.\n:::\n:::\n",
            place.name
        )),
        "notes" => deck(&format!(
            "::: slide one {{ title = \"T\" }}\n::: notes {{ {attrs} }}\nSay it.\n:::\n:::\n"
        )),
        "card" => deck(&format!(
            "::: slide one {{ template = metrics, title = \"T\" }}\n::: card {{ {attrs} }}\nText.\n:::\n:::\n"
        )),
        "figure" | "asset" if attrs.contains("src") => {
            doc(&format!("::: {} {{ {attrs} }}\n", place.name))
        }
        "figure" | "asset" => doc(&format!(
            "::: {} {{ src = \"{file}\", {attrs} }}\n",
            place.name
        )),
        "divider" => doc(&format!("::: divider {{ {attrs} }}\n")),
        "table" => doc(&format!(
            "::: table t {{ {attrs} }}\n| A |\n| --- |\n| x |\n:::\n"
        )),
        "code" => doc(&format!("```text {{ {attrs} }}\nx = 1\n```\n")),
        "span" => doc(&format!("See [the word]{{ {attrs} }} here.\n")),
        other => panic!("say how `{other}` is written in this test"),
    }
}

#[test]
fn every_attribute_in_every_place_has_an_effect_or_is_refused() {
    let mut keys: Vec<&str> = PLACES
        .iter()
        .flat_map(|p| p.keys.iter().map(|k| k.name))
        .chain(["frobnicate"])
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let assets = assets();
    for place in PLACES {
        for &key in &keys {
            let accepted = place.keys.iter().any(|k| k.name == key);
            let (value, beside) = if accepted { sample(key) } else { ("1", "") };
            let written = if beside.is_empty() {
                format!("{key} = {value}")
            } else {
                format!("{beside}, {key} = {value}")
            };
            let with = source(place, key, &written);
            let (set, report) = outcome(&with, &assets);
            if accepted {
                assert!(report.ok, "{}.{key}: {:#?}", place.name, report.diagnostics);
                let base = if key == "src" {
                    "src = \"a.png\""
                } else {
                    beside
                };
                let (baseline, _) = outcome(&source(place, key, base), &assets);
                assert_ne!(
                    set, baseline,
                    "{}.{key} is accepted and changes nothing",
                    place.name
                );
            } else {
                let at = u32::try_from(with.find(&written).expect("written")).expect("short");
                assert!(
                    report
                        .diagnostics
                        .iter()
                        .any(|d| (d.code == "S015" || d.code == "K005")
                            && d.span.is_some_and(|s| s.lo == at)),
                    "{}.{key} must be refused at byte {at}: {:#?}",
                    place.name,
                    report.diagnostics
                );
            }
        }
    }
}

#[test]
fn a_mistyped_key_is_offered_the_near_name() {
    let src = doc("::: callout { titel = \"T\" }\nBody.\n:::\n");
    let (_, report) = check_source(&src);
    let finding = &report.diagnostics[0];
    assert_eq!(finding.code, "S015");
    assert!(finding.message.contains("did you mean `title`?"));
    assert_eq!(finding.fixes[0].replacement, "title");

    let src = "+++\ntitel = \"T\"\n+++\n\nText.\n";
    let (_, report) = check_source(src);
    assert!(
        report.diagnostics[0]
            .message
            .contains("did you mean `title`?")
    );
    assert_eq!(report.diagnostics[0].span.map(|s| s.lo), Some(4));
}

#[test]
fn every_error_has_a_place() {
    let sources = [
        "+++\nkit = \"none-such\"\n+++\n\nText.\n".to_owned(),
        "+++\nkit = \"frisket\"\ncolumns = \"two\"\n+++\n".to_owned(),
        "+++\nkind = \"deck\"\ntheme = \"sepia\"\nslide_size = \"A0\"\n+++\n".to_owned(),
        doc("::: nonsense\n:::\n"),
        doc("::: callout role = jade\nx\n:::\n"),
        doc("::: figure { src = \"a.png\", scale = 9 }\n"),
        doc("::: figure { src = \"a.png\", caption = Loose words }\n"),
        doc("::: figure { src = \"bad.toml\" }\n"),
        doc("``` { frobnicate = 1 }\n```\n"),
        doc("# T { numbered = false }\n"),
        doc("$$ x = 1 $$\n"),
        doc("See @fig:nowhere.\n"),
    ];
    let mut with_bad_figure = assets();
    with_bad_figure
        .tympan_sources
        .insert("bad.toml".to_owned(), b"[figure]\nareas = \"a\"\n".to_vec());
    for src in &sources {
        let (_, report) = outcome(src, &with_bad_figure);
        assert!(!report.ok, "expected an error for {src:?}");
        for d in &report.diagnostics {
            assert!(d.span.is_some(), "{d:?} has no place in {src:?}");
        }
    }
}

/// `#64`: a key that this kind of source would not draw is refused with what to write instead.
#[test]
fn a_frontmatter_key_without_effect_is_refused() {
    let cases = [
        ("theme = \"dark\"", "white paper"),
        ("slide_size = \"widescreen\"", "`page` instead"),
        ("columns = 3", "1 or 2"),
        ("subtitle = \"S\"", "under a title"),
        ("kind = \"deck\"\npage = \"a4\"", "`slide_size`"),
        ("kind = \"deck\"\ncolumns = 2", "split"),
        ("kind = \"deck\"\nnumbering = true", "numbered"),
        ("kind = \"deck\"\n[meta]\nauthor = \"A\"", "kicker"),
    ];
    for (lines, advice) in cases {
        let src = format!("+++\n{lines}\n+++\n");
        let (_, report) = outcome(&src, &assets());
        let finding = report
            .diagnostics
            .iter()
            .find(|d| d.code == "S015")
            .unwrap_or_else(|| panic!("{lines}: {:#?}", report.diagnostics));
        assert!(
            finding.message.contains(advice),
            "{lines}: {}",
            finding.message
        );
        assert!(finding.span.is_some_and(|s| s.lo >= 4), "{lines}");
    }
    let (_, light) = check_source("+++\ntheme = \"light\"\n+++\n\nText.\n");
    assert!(light.ok, "{:#?}", light.diagnostics);
}

/// `#51`: a directive where text is read is refused at its place, never printed.
#[test]
fn a_directive_in_text_is_refused_where_it_stands() {
    let directive = "::: figure { src = \"a.png\" }";
    let bodies = [
        format!("| A | B |\n| --- | --- |\n| x | {directive} |\n"),
        format!("| {directive} | B |\n| --- | --- |\n| x | y |\n"),
        format!("- {directive}\n"),
        format!("1. {directive}\n"),
        format!("# {directive}\n"),
        format!("  {directive}\n"),
        format!("Some words\n  {directive}\n"),
    ];
    for body in bodies {
        let src = doc(&body);
        let at = u32::try_from(src.find(":::").expect("written")).expect("short");
        let (_, report) = outcome(&src, &assets());
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.code == "S017" && d.span.is_some_and(|s| s.lo == at)),
            "{body:?}: {:#?}",
            report.diagnostics
        );
    }
}

/// `#53`: the title slide takes the deck's title, and a blank slide is refused.
#[test]
fn a_title_slide_takes_the_deck_title_and_a_blank_slide_is_refused() {
    let (_, report) = outcome(
        &deck("::: slide cover { template = title }\n:::\n"),
        &assets(),
    );
    assert!(report.ok, "{:#?}", report.diagnostics);
    assert!(
        report.reading[0].summary.contains("Test deck"),
        "{}",
        report.reading[0].summary
    );
    for body in [
        "::: slide one {}\n::: notes\nSay it.\n:::\n:::\n",
        "::: slide one { title = \"T\" }\n:::\n::: slide two {}\n:::\n",
        "",
    ] {
        let src = if body.starts_with("::: slide one {}") {
            format!("+++\nkind = \"deck\"\n+++\n\n{body}")
        } else {
            deck(body)
        };
        let (_, report) = outcome(&src, &assets());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "L013"),
            "{body:?}: {:#?}",
            report.diagnostics
        );
    }
}

/// A block that a template or a box would leave out is refused at the block.
#[test]
fn a_block_that_would_not_be_drawn_is_refused() {
    let slide = |attrs: &str, body: &str| deck(&format!("::: slide s {{ {attrs} }}\n{body}:::\n"));
    let cases = [
        (slide("template = title", "Lost words.\n"), "Lost words"),
        (
            slide(
                "template = split, title = \"T\", kicker = \"K\"",
                "Words.\n",
            ),
            ":::",
        ),
        (
            slide("template = split, title = \"T\"", "```\nlost\n```\n"),
            "```",
        ),
        (
            slide(
                "template = split, title = \"T\"",
                "::: figure { src = \"a.png\" }\n::: figure { src = \"b.png\" }\n",
            ),
            "::: figure { src = \"b",
        ),
        (
            slide("template = figure, title = \"T\"", "Lost words.\n"),
            "Lost words",
        ),
        (
            slide("template = metrics, title = \"T\"", "Lost words.\n"),
            "Lost words",
        ),
        (deck("Lost words.\n"), "Lost words"),
        (doc("::: callout\n- lost item\n:::\n"), "- lost"),
        (doc("::: card { title = \"T\" }\nx\n:::\n"), "::: card"),
        (doc("::: figure-grid\n:::\n"), "::: figure-grid"),
    ];
    for (src, at) in cases {
        let (_, report) = outcome(&src, &assets());
        let lo = u32::try_from(src.find(at).expect("written")).expect("short");
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| matches!(d.code.as_str(), "R006" | "S010")
                    && d.span.is_some_and(|s| s.lo == lo)),
            "{src:?}: {:#?}",
            report.diagnostics
        );
    }
}
