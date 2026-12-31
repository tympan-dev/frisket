//! Frisket CLI edge (`#[tauten::startup]` mints narrow `ReadDir` / `WriteDir` capabilities).

#![forbid(unsafe_code)]

mod apps_script;
mod mcp;
mod mcp_render;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use frisket_engine::{
    HARD_MAX_ROUNDS, check_against_before, check_deck_with_assets, check_source_with_assets,
    collect_asset_paths, fix_source, format_source, guide_topic, is_deck_source,
    missing_figure_data, reconcile_doc_empty, reconcile_snapshot_json_for_tab,
    render_deck_html_with_assets, render_deck_pdf_with_assets, render_deck_pptx_with_assets,
    render_source_docx_with_assets, render_source_html_with_assets, render_source_html_workbench,
    render_source_pdf_with_assets, render_source_typst_with_assets,
};
use frisket_model::diag::Report;
use frisket_model::layout::AssetMap;
use tauten::cap::{ReadDir, WriteDir};

#[tauten::startup]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("frisket {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "guide" => cmd_guide(args.get(1).map_or("", String::as_str)),
        "check" => cmd_check(&args[1..]),
        "fix" => cmd_fix(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "render" => cmd_render(&args[1..]),
        "reconcile" => cmd_reconcile(&args[1..]),
        "apps-script" => apps_script::cmd_apps_script(&args[1..]),
        "mcp" => mcp::serve(),
        other => {
            eprintln!(
                "frisket: unknown command `{other}` (try `frisket --help` or `frisket guide`)"
            );
            ExitCode::from(2)
        }
    }
}

fn cmd_guide(topic: &str) -> ExitCode {
    let Some(text) = guide_topic(topic) else {
        eprintln!("frisket: unknown guide topic `{topic}`; try `slides` or `blocks`");
        return ExitCode::from(2);
    };
    print!("{text}");
    ExitCode::SUCCESS
}

#[tauten::startup]
fn read_doc_and_assets(path_str: &str) -> Result<(String, AssetMap), String> {
    let path = Path::new(path_str);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("invalid file path `{path_str}`"))?;
    let dir =
        ReadDir::open(parent).map_err(|e| format!("could not open `{}`: {e}", parent.display()))?;
    let src = dir
        .read_to_string(file_name)
        .map_err(|e| format!("could not read `{path_str}`: {e}"))?;

    let mut assets = AssetMap::default();
    for rel in collect_asset_paths(&src) {
        if rel.ends_with(".png")
            && let Ok(bytes) = dir.read(&rel)
        {
            assets.pngs.insert(rel, bytes);
        } else if rel.ends_with(".toml")
            && let Ok(bytes) = dir.read(&rel)
        {
            assets.tympan_sources.insert(rel, bytes);
        }
    }
    for path in missing_figure_data(&assets) {
        if let Ok(bytes) = dir.read(&path) {
            assets.figure_data.insert(path, bytes);
        }
    }
    Ok((src, assets))
}

#[tauten::startup]
fn write_output(out_path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = out_path
        .file_name()
        .ok_or_else(|| format!("invalid output path `{}`", out_path.display()))?;
    let dir = WriteDir::open(parent)
        .map_err(|e| format!("could not open `{}`: {e}", parent.display()))?;
    dir.write(file_name, bytes)
        .map_err(|e| format!("failed writing `{}`: {e}", out_path.display()))
}

fn cmd_check(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: frisket check <file.md> [--before <old.md>] [--format json|text]");
        return ExitCode::from(2);
    };
    let format = parse_flag(&args[1..], "--format").unwrap_or("json");
    let before_path = parse_flag(&args[1..], "--before");
    let (src, assets) = match read_doc_and_assets(path) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    };
    let (_placed, report) = if let Some(bp) = before_path {
        let (before_src, _) = match read_doc_and_assets(bp) {
            Ok(pair) => pair,
            Err(msg) => {
                eprintln!("frisket: {msg}");
                return ExitCode::from(2);
            }
        };
        check_against_before(bp, &before_src, &src, &assets)
    } else if is_deck_source(&src) {
        let (_, r) = check_deck_with_assets(&src, &assets);
        (None, r)
    } else {
        check_source_with_assets(&src, &assets)
    };
    print_report(path, &src, &report, format);
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn cmd_fix(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: frisket fix <file.md> [--in-place] [--format json|text]");
        return ExitCode::from(2);
    };
    let in_place = args.iter().any(|a| a == "--in-place");
    let format = parse_flag(&args[1..], "--format").unwrap_or("text");
    let (src, assets) = match read_doc_and_assets(path) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    };
    let outcome = fix_source(&src, &assets, HARD_MAX_ROUNDS);
    if in_place && outcome.changed {
        if let Err(msg) = write_output(Path::new(path), outcome.fixed_source.as_bytes()) {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    } else if !in_place && format == "source" {
        print!("{}", outcome.fixed_source);
        return ExitCode::SUCCESS;
    }
    if format == "json" {
        if let Ok(json) = serde_json::to_string_pretty(&outcome) {
            println!("{json}");
        }
    } else {
        print_report(path, &outcome.fixed_source, &outcome.report, "text");
        println!(
            "  fixed: {} change(s) applied in {} round(s)",
            outcome.applied.len(),
            outcome.rounds
        );
    }
    if outcome.report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: frisket fmt <file.md> [--check]");
        return ExitCode::from(2);
    };
    let check_only = args.iter().any(|a| a == "--check");
    let (src, _) = match read_doc_and_assets(path) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    };
    let (formatted, report) = format_source(&src);
    let Some(out) = formatted else {
        print_report(path, &src, &report, "text");
        return ExitCode::from(1);
    };
    if check_only && out != src {
        eprintln!("{path}: not canonically formatted (run `frisket fmt {path}`)");
        return ExitCode::from(1);
    }
    if !check_only {
        print!("{out}");
    }
    ExitCode::SUCCESS
}

fn cmd_render(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!(
            "usage: frisket render <file.md> -o <out.pdf|out.docx|out.pptx|out.html|out.typ|out.gdoc.json> [--before <old.md>] [--tab <id>]"
        );
        return ExitCode::from(2);
    };
    let Some(out_path) = parse_output_flag(&args[1..]) else {
        eprintln!("frisket render: missing `-o <output>`");
        return ExitCode::from(2);
    };
    let before_path = parse_flag(&args[1..], "--before");
    let tab_id = parse_flag(&args[1..], "--tab").map(str::to_owned);
    let (src, assets) = match read_doc_and_assets(path) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    };
    let out_name = out_path.to_str().unwrap_or("").to_ascii_lowercase();
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let deck_mode = is_deck_source(&src);

    let (bytes_opt, report) = if out_name.ends_with(".gdoc.json") {
        let (_, json_opt, r) = reconcile_doc_empty(&src, &assets, tab_id);
        (json_opt.map(String::into_bytes), r)
    } else if ext == "pptx" {
        render_deck_pptx_with_assets(&src, &assets)
    } else if ext == "docx" {
        render_source_docx_with_assets(&src, &assets)
    } else if ext == "typ" {
        let (t, r) = render_source_typst_with_assets(&src, &assets);
        (t.map(String::into_bytes), r)
    } else if ext == "pdf" {
        if deck_mode {
            render_deck_pdf_with_assets(&src, &assets)
        } else {
            render_source_pdf_with_assets(&src, &assets)
        }
    } else if deck_mode {
        let (h, r) = render_deck_html_with_assets(&src, &assets);
        (h.map(String::into_bytes), r)
    } else if let Some(bp) = before_path {
        let (before_src, _) = match read_doc_and_assets(bp) {
            Ok(pair) => pair,
            Err(msg) => {
                eprintln!("frisket: {msg}");
                return ExitCode::from(2);
            }
        };
        let (h, r) = render_source_html_workbench(bp, &before_src, &src, &assets);
        (h.map(String::into_bytes), r)
    } else {
        let (h, r) = render_source_html_with_assets(&src, &assets);
        (h.map(String::into_bytes), r)
    };
    let Some(bytes) = bytes_opt else {
        print_report(path, &src, &report, "text");
        return ExitCode::from(1);
    };
    if let Err(msg) = write_output(&out_path, &bytes) {
        eprintln!("frisket: {msg}");
        return ExitCode::from(2);
    }
    print_report(path, &src, &report, "text");
    ExitCode::SUCCESS
}

fn cmd_reconcile(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!(
            "usage: frisket reconcile <file.md> (--snapshot <live.json> | --empty) [--tab <id-or-title>] -o <patch.json>"
        );
        return ExitCode::from(2);
    };
    let empty_mode = args[1..].iter().any(|a| a == "--empty");
    let snap_path = parse_flag(&args[1..], "--snapshot");
    let tab_opt = parse_flag(&args[1..], "--tab");
    if !empty_mode && snap_path.is_none() {
        eprintln!(
            "frisket reconcile: pass `--snapshot <baseline.json>` (exported from the @OnlyCurrentDoc sidebar via `frisket apps-script docs|slides`) or `--empty` (for a blank Google Doc)"
        );
        return ExitCode::from(2);
    }
    let Some(out_path) = parse_output_flag(&args[1..]) else {
        eprintln!("frisket reconcile: missing `-o <patch.json>`");
        return ExitCode::from(2);
    };
    let (src, assets) = match read_doc_and_assets(path) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("frisket: {msg}");
            return ExitCode::from(2);
        }
    };
    if empty_mode && is_deck_source(&src) {
        eprintln!(
            "frisket reconcile: `--empty` applies to Google Docs only; for a new Google Slides deck run `frisket render {path} -o deck.pptx` (`File > Import slides`), then export `slide-baseline.json` from `frisket apps-script slides` for comment-safe updates"
        );
        return ExitCode::from(2);
    }
    let mut blame = (path.as_str(), src.clone());
    let (patch_opt, report) = if empty_mode {
        let (_, json_opt, r) = reconcile_doc_empty(&src, &assets, tab_opt.map(str::to_owned));
        (json_opt, r)
    } else if let Some(sp) = snap_path {
        let (snap_src, _) = match read_doc_and_assets(sp) {
            Ok(pair) => pair,
            Err(msg) => {
                eprintln!("frisket: {msg}");
                return ExitCode::from(2);
            }
        };
        let (json, r) = reconcile_snapshot_json_for_tab(&snap_src, &src, &assets, tab_opt);
        if r.diagnostics.iter().any(|d| d.code == "C005") {
            blame = (sp, snap_src);
        }
        (json, r)
    } else {
        return ExitCode::from(2);
    };
    let Some(patch_json) = patch_opt else {
        print_report(blame.0, &blame.1, &report, "text");
        return ExitCode::from(1);
    };
    if let Err(msg) = write_output(&out_path, patch_json.as_bytes()) {
        eprintln!("frisket: {msg}");
        return ExitCode::from(2);
    }
    print_report(blame.0, &blame.1, &report, "text");
    ExitCode::SUCCESS
}

pub(crate) fn parse_flag<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == flag {
            return Some(args[i + 1].as_str());
        }
        i += 1;
    }
    None
}

pub(crate) fn parse_output_flag(args: &[String]) -> Option<PathBuf> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == "-o" || args[i] == "--output" {
            return Some(PathBuf::from(&args[i + 1]));
        }
        i += 1;
    }
    None
}

/// The 1-based line and column (in characters) of byte `offset`.
fn line_column(src: &str, offset: u32) -> (usize, usize) {
    let at = usize::try_from(offset).unwrap_or(usize::MAX);
    let before = src
        .char_indices()
        .take_while(|(idx, _)| *idx < at)
        .map(|(_, ch)| ch);
    before.fold((1, 1), |(line, column), ch| {
        if ch == '\n' {
            (line + 1, 1)
        } else {
            (line, column + 1)
        }
    })
}

fn print_report(path: &str, src: &str, report: &Report, format: &str) {
    if format == "text" {
        let status = if report.ok { "ok" } else { "FAILED" };
        println!(
            "{path}: {status}, {} error(s), {} warning(s), {} page(s), kit {}",
            report.errors, report.warnings, report.pages, report.kit
        );
        for page in &report.reading {
            println!(
                "  page {} (fill {}%): {}",
                page.page, page.fill_percent, page.summary
            );
        }
        for d in &report.diagnostics {
            let (line, column) = line_column(src, d.span.map_or(0, |s| s.lo));
            println!(
                "{path}:{line}:{column}: [{}] {:?}: {}",
                d.code, d.severity, d.message
            );
            for fix in &d.fixes {
                println!("    fix: {}", fix.description);
            }
        }
    } else if let Ok(json) = serde_json::to_string_pretty(report) {
        println!("{json}");
    }
}

fn print_usage() {
    println!("frisket — checked document typesetter for agents");
    println!("  frisket guide [slides|blocks]");
    println!("  frisket check <file.md> [--before <old.md>] [--format json|text]");
    println!("  frisket fix <file.md> [--in-place] [--format json|text]");
    println!("  frisket fmt <file.md> [--check]");
    println!(
        "  frisket render <file.md> -o <out.pdf|out.docx|out.pptx|out.html|out.typ|out.gdoc.json> [--before <old.md>] [--tab <id>]"
    );
    println!(
        "  frisket reconcile <file.md> (--snapshot <live.json> | --empty) [--tab <id-or-title>] -o <patch.json>"
    );
    println!(
        "  frisket apps-script <docs|slides> [--mode standalone|library|stub] [--library-id <ID>] [-o <dir>]"
    );
    println!("  frisket mcp");
    println!("  frisket --version");
}
