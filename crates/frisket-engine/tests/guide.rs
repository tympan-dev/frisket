//! Self-test for `frisket fix`, `--before` and the workbench (`#15`).

use frisket_engine::{
    check_against_before, check_source_with_assets, fix_source, render_source_html_workbench,
};
use frisket_model::layout::AssetMap;

#[test]
fn frisket_fix_cures_slide_aspect_h4_and_inline_role_attribute() {
    // 1. Deck frontmatter typo `slide_aspect` -> `slide_size` (`#37`).
    let bad_deck = "\
+++
title = \"Q4 Review\"
kit = \"executive\"
kind = \"deck\"
slide_aspect = \"16:9\"
+++

::: slide cover { template = title }
:::
";
    let deck_fix = fix_source(bad_deck, &AssetMap::default(), 8);
    assert!(deck_fix.changed);
    assert!(deck_fix.report.ok, "{:#?}", deck_fix.report.diagnostics);
    assert!(deck_fix.fixed_source.contains("slide_size = \"16:9\""));
    assert_eq!(deck_fix.applied[0].code, "S005");

    // 2. Heading `####` (`S014`) auto-fix (`#37`).
    let deep_doc = "\
+++
title = \"Fix Regression\"
kit = \"executive\"
+++

# Section

## Subsection

#### Too Deep

Body paragraph.
";
    let deep_fix = fix_source(deep_doc, &AssetMap::default(), 8);
    assert!(deep_fix.changed);
    assert!(deep_fix.report.ok, "{:#?}", deep_fix.report.diagnostics);
    assert!(deep_fix.fixed_source.contains("### Too Deep"));
    assert_eq!(deep_fix.applied[0].code, "S014");

    // 3. Inline `[svc]{ role = blue }` (`K005`) auto-fix (`#37`).
    let role_doc = "\
+++
title = \"Role Regression\"
kit = \"executive\"
+++

# Section

Call [ledger-api]{ role = blue } now.
";
    let role_fix = fix_source(role_doc, &AssetMap::default(), 8);
    assert!(role_fix.changed);
    assert!(role_fix.report.ok, "{:#?}", role_fix.report.diagnostics);
    assert!(
        role_fix
            .fixed_source
            .contains("[ledger-api]{ service = blue }")
    );
    assert_eq!(role_fix.applied[0].code, "K005");
}

#[test]
fn frisket_fix_cures_color_word_and_never_regresses() {
    let broken = "\
+++
title = \"Broken Doc\"
kit = \"frisket\"
page = \"letter\"
+++

# Overview

Status is [Active]{ badge = purple }.
";
    let outcome = fix_source(broken, &AssetMap::default(), 8);
    assert!(outcome.changed, "expected fix to modify document");
    assert!(
        outcome.report.ok,
        "expected clean check after fix: {:#?}",
        outcome.report.diagnostics
    );
    assert!(outcome.fixed_source.contains("badge = iris"));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].code, "K004");

    // Re-running on clean doc is a no-op with 0 rounds.
    let second = fix_source(&outcome.fixed_source, &AssetMap::default(), 8);
    assert!(!second.changed);
    assert_eq!(second.rounds, 0);
}

#[test]
fn check_before_and_html_workbench_report_changed_blocks() {
    let v1 = "\
+++
title = \"Design v1\"
kit = \"frisket\"
page = \"letter\"
+++

# Context

Initial baseline paragraph.
";
    let v2 = "\
+++
title = \"Design v1\"
kit = \"frisket\"
page = \"letter\"
+++

# Context

Updated paragraph with new latency targets.

# Rollout

Phased canary rollout across regions.
";
    let (_placed, rep) = check_against_before("v1.md", v1, v2, &AssetMap::default());
    assert!(rep.ok);
    let changes = rep.changes.expect("changes populated");
    assert_eq!(changes.before_name, "v1.md");
    assert!(changes.blocks_changed >= 1);
    assert!(changes.blocks_added >= 1);

    let (html, wb_rep) = render_source_html_workbench("v1.md", v1, v2, &AssetMap::default());
    assert!(wb_rep.ok);
    let html = html.expect("workbench HTML");
    assert!(html.contains("hunk-changed"));
    assert!(html.contains("Copy All for Google Docs"));
    assert!(html.contains("v1.md"));

    // Verify editorial kit renders cleanly with Source Serif 4.
    let editorial = v2.replace("kit = \"frisket\"", "kit = \"editorial\"");
    let (_, ed_rep) = check_source_with_assets(&editorial, &AssetMap::default());
    assert!(ed_rep.ok, "{:#?}", ed_rep.diagnostics);
    assert_eq!(ed_rep.kit, "editorial");
}
