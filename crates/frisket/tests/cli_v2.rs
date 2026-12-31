//! Integration tests for Frisket v1.1.0 CLI (`#34`):
//! - `frisket reconcile --empty [--tab ...]`
//! - `frisket render -o out.gdoc.json`
//! - `frisket reconcile --snapshot v2.json --tab ...`
//! - `frisket apps-script <docs|slides> --mode standalone|library|stub`

use std::fs;
use std::process::Command;

fn frisket_bin() -> &'static str {
    env!("CARGO_BIN_EXE_frisket")
}

#[test]
fn cli_reconcile_empty_render_gdoc_json_and_apps_script_modes() {
    let dir = std::env::temp_dir().join(format!("frisket-cli-v2-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir temp");

    let doc_path = dir.join("spec.md");
    fs::write(
        &doc_path,
        concat!(
            "+++\n",
            "title = \"Sync Spec\"\n",
            "kit = \"executive\"\n",
            "page = \"pageless\"\n",
            "+++\n\n",
            "# Overview\n\n",
            "Body with [edge-gateway]{ service = blue }.\n",
        ),
    )
    .expect("write doc");

    // 1. `frisket reconcile --empty --tab t.0 -o patch.json`
    let empty_patch = dir.join("empty.patch.json");
    let out = Command::new(frisket_bin())
        .args([
            "reconcile",
            doc_path.to_str().expect("path"),
            "--empty",
            "--tab",
            "t.0",
            "-o",
            empty_patch.to_str().expect("out"),
        ])
        .output()
        .expect("run reconcile --empty");
    assert!(
        out.status.success(),
        "reconcile --empty failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let patch_text = fs::read_to_string(&empty_patch).expect("read empty patch");
    assert!(patch_text.contains("frisket.patch/v2"));
    assert!(patch_text.contains("t.0"));

    // 2. `frisket render -o out.gdoc.json`
    let gdoc_out = dir.join("out.gdoc.json");
    let out2 = Command::new(frisket_bin())
        .args([
            "render",
            doc_path.to_str().expect("path"),
            "-o",
            gdoc_out.to_str().expect("out"),
        ])
        .output()
        .expect("run render .gdoc.json");
    assert!(
        out2.status.success(),
        "render .gdoc.json failed: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let gdoc_text = fs::read_to_string(&gdoc_out).expect("read gdoc json");
    assert!(gdoc_text.contains("frisket.patch/v2"));

    // 3. `frisket apps-script docs --mode stub --library-id LIB123 -o <dir>`
    let gas_dir = dir.join("gas");
    fs::create_dir_all(&gas_dir).expect("mkdir gas");
    let out3 = Command::new(frisket_bin())
        .args([
            "apps-script",
            "docs",
            "--mode",
            "stub",
            "--library-id",
            "LIB123",
            "-o",
            gas_dir.to_str().expect("gas dir"),
        ])
        .output()
        .expect("run apps-script docs stub");
    assert!(
        out3.status.success(),
        "apps-script docs stub failed: {}",
        String::from_utf8_lossy(&out3.stderr)
    );
    let stub_gs = fs::read_to_string(gas_dir.join("frisket-docs-stub.gs")).expect("stub gs");
    let manifest = fs::read_to_string(gas_dir.join("appsscript.json")).expect("manifest");
    assert!(stub_gs.contains("@OnlyCurrentDoc"));
    assert!(stub_gs.contains("FrisketLib.exportFrisketBaseline"));
    assert!(manifest.contains("LIB123"));
    assert!(manifest.contains("documents.currentonly"));

    // 4. `frisket apps-script slides --mode standalone` to stdout
    let out4 = Command::new(frisket_bin())
        .args(["apps-script", "slides", "--mode", "standalone"])
        .output()
        .expect("run apps-script slides");
    assert!(out4.status.success());
    let slides_gs = String::from_utf8_lossy(&out4.stdout);
    assert!(slides_gs.contains("exportFrisketSlideBaseline"));

    // 5. `frisket reconcile deck.md --empty` must exit non-zero with helpful `.pptx` + sidebar hint (#38).
    let deck_path = dir.join("deck.md");
    fs::write(
        &deck_path,
        "+++\ntitle = \"Deck\"\nkit = \"executive\"\nkind = \"deck\"\nslide_size = \"16:9\"\n+++\n\n::: slide s1 { template = title }\n:::\n",
    )
    .expect("write deck");
    let deck_out = Command::new(frisket_bin())
        .args([
            "reconcile",
            deck_path.to_str().expect("deck path"),
            "--empty",
            "-o",
            dir.join("deck.patch.json").to_str().expect("out"),
        ])
        .output()
        .expect("run reconcile --empty on deck");
    assert!(!deck_out.status.success());
    let stderr = String::from_utf8_lossy(&deck_out.stderr);
    assert!(stderr.contains("deck.pptx") && stderr.contains("apps-script slides"));

    let _ = fs::remove_dir_all(&dir);
}

/// A document rendered over an earlier one is as open to others as that one was.
#[cfg(unix)]
#[test]
fn a_replaced_output_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("frisket-modes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let (source, out) = (dir.join("note.md"), dir.join("note.html"));
    fs::write(
        &source,
        "+++\ntitle = \"Note\"\nkit = \"executive\"\n+++\n\nA short note.\n",
    )
    .expect("write the source");
    for mode in [0o600, 0o640] {
        fs::write(&out, "old").expect("write the old output");
        fs::set_permissions(&out, fs::Permissions::from_mode(mode)).expect("set the mode");
        let run = Command::new(frisket_bin())
            .args(["render", source.to_str().expect("source"), "-o"])
            .arg(&out)
            .output()
            .expect("run render");
        assert!(run.status.success(), "{run:?}");
        assert_ne!(fs::read(&out).expect("read the output"), b"old");
        let now = fs::metadata(&out).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(now, mode);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_text_report_gives_file_line_column_and_the_fix() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-places");
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("doc.md");
    fs::write(
        &path,
        "# Title\n\n::: callout { frobnicate = 3 }\nBody.\n:::\n",
    )
    .expect("write");
    let out = Command::new(frisket_bin())
        .args(["check", path.to_str().expect("path"), "--format", "text"])
        .output()
        .expect("run check");
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    let place = format!("{}:3:15: [S015] Error:", path.display());
    assert!(text.contains(&place), "{text}");
}
