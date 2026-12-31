//! The data file of an embedded chart reaches it from the command line and over MCP (`#81`).

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const DOC: &str = "+++\ntitle = \"Well\"\nkit = \"executive\"\n+++\n\n\
::: figure well { src = \"figures/well.toml\", caption = \"The well\" }\n";
const CHART: &str = "[figure]\ntitle = \"Water in the well\"\n[chart.level]\ndata = \"well.csv\"\n\
x = \"day\"\nseries = [{ column = \"metres\", label = \"Level\" }]\n";
const DATA: &str = "day,metres\n1,2\n2,4\n3,3\n";

#[test]
fn the_command_line_reads_the_data_beside_the_figure() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("chart-data");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("figures")).expect("mkdir");
    fs::write(dir.join("doc.md"), DOC).expect("the document");
    fs::write(dir.join("figures/well.toml"), CHART).expect("the figure");
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_frisket"))
            .arg("check")
            .arg(dir.join("doc.md"))
            .args(["--format", "text"])
            .output()
            .expect("run check")
    };
    let without = check();
    assert_eq!(without.status.code(), Some(1), "{without:?}");
    assert!(String::from_utf8_lossy(&without.stdout).contains("well.csv"));
    fs::write(dir.join("figures/well.csv"), DATA).expect("the data");
    let with = check();
    assert!(with.status.success(), "{with:?}");
}

#[test]
fn no_format_is_written_for_a_refused_figure() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("refused-figure");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("figures")).expect("mkdir");
    fs::write(dir.join("doc.md"), DOC).expect("the document");
    fs::write(dir.join("figures/well.toml"), CHART).expect("the figure");
    for ext in ["typ", "pdf", "html", "docx", "gdoc.json"] {
        let out = dir.join(format!("doc.{ext}"));
        let run = Command::new(env!("CARGO_BIN_EXE_frisket"))
            .arg("render")
            .arg(dir.join("doc.md"))
            .arg("-o")
            .arg(&out)
            .output()
            .expect("run render");
        assert_eq!(run.status.code(), Some(1), "{ext}: {run:?}");
        assert!(!out.exists(), "{ext} was written");
    }
    let answer = rendered_as("typ", &json!({ "figures/well.toml": CHART }));
    assert_eq!(answer["ok"], false);
    assert_eq!(answer["data"], Value::Null);
}

#[test]
fn mcp_takes_the_data_in_files() {
    let with = json!({ "figures/well.toml": CHART, "figures/well.csv": DATA });
    let without = json!({ "figures/well.toml": CHART });
    assert_eq!(rendered(&with)["ok"], true);
    assert_eq!(rendered(&without)["ok"], false);
}

fn rendered(files: &Value) -> Value {
    rendered_as("html", files)
}

fn rendered_as(format: &str, files: &Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "render", "arguments": { "source": DOC, "files": files, "format": format } }
    });
    let mut server = Command::new(env!("CARGO_BIN_EXE_frisket"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the server");
    let mut input = server.stdin.take().expect("its input");
    writeln!(input, "{request}").expect("send");
    drop(input);
    let out = server.wait_with_output().expect("its answer");
    let answer: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .expect("text");
    serde_json::from_str(text).expect("a report")
}
