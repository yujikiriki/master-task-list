//! xtask: boundary check, build-seed, pack-html.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use core::{
    Bucket, Metadata, Task, TaskId, TaskState, TaskText, Timestamp, TopicId, TopicName, Year,
};
use shell::CrdtDoc;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".into());
    let result = match cmd.as_str() {
        "check-boundary" => check_boundary(),
        "build-seed" => build_seed(args.next()),
        "pack-html" => pack_html(),
        "help" | "-h" | "--help" => {
            println!(
                "xtask commands:\n  check-boundary\n  build-seed [portfolio.json]\n  pack-html"
            );
            Ok(())
        }
        other => Err(format!("unknown command: {other}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace")
        .to_path_buf()
}

fn check_boundary() -> Result<(), String> {
    let core_toml = workspace_root().join("crates/core/Cargo.toml");
    let text = fs::read_to_string(&core_toml).map_err(|e| e.to_string())?;
    let forbidden = ["loro", "web-sys", "js-sys", "wasm-bindgen", "getrandom"];
    let mut leaks = Vec::new();
    for dep in forbidden {
        // Match dependency keys, not random mentions in comments if possible.
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with(dep)
                || trimmed.contains(&format!("{dep} "))
                || trimmed.contains(&format!("{dep}="))
                || trimmed.contains(&format!("{dep} ="))
            {
                leaks.push(dep);
                break;
            }
        }
    }
    // Also scan core sources for forbidden crate imports.
    let core_src = workspace_root().join("crates/core/src");
    for entry in walk_rs(&core_src)? {
        let src = fs::read_to_string(&entry).map_err(|e| e.to_string())?;
        for dep in forbidden {
            if src.contains(&format!("use {dep}"))
                || src.contains(&format!("{dep}::"))
                || src.contains(&format!("extern crate {dep}"))
            {
                leaks.push(dep);
            }
        }
    }
    leaks.sort();
    leaks.dedup();
    if !leaks.is_empty() {
        return Err(format!(
            "crates/core boundary violation — forbidden deps/imports: {}",
            leaks.join(", ")
        ));
    }
    println!("check-boundary: ok");
    Ok(())
}

fn walk_rs(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_rs(&path)?);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(out)
}

fn build_seed(explicit: Option<String>) -> Result<(), String> {
    let root = workspace_root();
    let json_path = explicit
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("master-task-portfolio-state-2026-08-13T19-56-50-131Z.json"));
    let raw = fs::read_to_string(&json_path).map_err(|e| format!("read {json_path:?}: {e}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("parse json: {e}"))?;
    let state = portfolio_to_task_state(&value)?;
    let doc = CrdtDoc::from_task_state(&state);
    let bytes = doc.export_snapshot();
    let out_dir = root.join("crates/app/seed");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let out = out_dir.join("portfolio.loro");
    fs::write(&out, bytes).map_err(|e| e.to_string())?;
    println!(
        "build-seed: wrote {} ({} tasks, {} topics)",
        out.display(),
        state.tasks.len(),
        state.topics.len()
    );
    Ok(())
}

fn portfolio_to_task_state(value: &serde_json::Value) -> Result<TaskState, String> {
    let tasks = value
        .get("tasks")
        .and_then(|t| t.as_array())
        .ok_or("missing tasks array")?;

    let mut state = TaskState::empty();
    state.schema_version = 1;

    // Sort by overall order.
    let mut items: Vec<&serde_json::Value> = tasks.iter().collect();
    items.sort_by_key(|t| {
        t.get("order")
            .and_then(|o| o.get("overall"))
            .and_then(|n| n.as_u64())
            .unwrap_or(u64::MAX)
    });

    for item in items {
        let id = TaskId::new(
            item.get("id")
                .and_then(|v| v.as_str())
                .ok_or("task missing id")?,
        );
        let text = TaskText::try_new(
            item.get("text")
                .and_then(|v| v.as_str())
                .ok_or("task missing text")?,
        )
        .map_err(|_| "empty task text")?;

        let export_bucket = item
            .get("bucket")
            .and_then(|v| v.as_str())
            .unwrap_or("active");
        let completed = item
            .get("completed")
            .and_then(|v| v.as_bool())
            .unwrap_or(export_bucket == "done");

        let (bucket, year, topic) = if export_bucket == "done" {
            let origin = item.get("origin").cloned().unwrap_or(serde_json::Value::Null);
            let bucket = origin
                .get("bucket")
                .and_then(|v| v.as_str())
                .and_then(Bucket::parse)
                .unwrap_or(Bucket::ActiveProjects);
            let year = origin
                .get("year")
                .and_then(|v| v.as_str())
                .and_then(|y| Year::try_new(y).ok());
            let topic = origin
                .get("topic")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty() && *s != "Completed")
                .map(TopicId::new);
            (bucket, year, topic)
        } else {
            let bucket = Bucket::parse(export_bucket).unwrap_or(Bucket::ActiveProjects);
            let year = item
                .get("year")
                .and_then(|v| v.as_str())
                .and_then(|y| Year::try_new(y).ok());
            let topic = item
                .get("topic")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(TopicId::new);
            (bucket, year, topic)
        };

        if let Some(ref t) = topic {
            state
                .topics
                .entry(t.clone())
                .or_insert_with(|| TopicName::new(t.as_str()));
        }

        let mut metadata = Metadata::new();
        if let Some(meta) = item.get("meta").and_then(|v| v.as_str()) {
            metadata.insert("meta", meta);
        }
        if let Some(html) = item.get("textHtml").and_then(|v| v.as_str()) {
            metadata.insert("textHtml", html);
        }
        if let Some(origin) = item.get("origin") {
            metadata.insert("origin", origin.to_string());
        }

        let task = Task {
            id: id.clone(),
            text,
            completed,
            bucket,
            year,
            topic,
            created_at: Timestamp::from_millis(0),
            updated_at: Timestamp::from_millis(0),
            metadata,
        };
        state.order.push(id.clone());
        state.tasks.insert(id, task);
    }

    // Ensure topics map is complete/stable.
    let _topics: BTreeMap<_, _> = state.topics.clone();
    Ok(state)
}

fn pack_html() -> Result<(), String> {
    let root = workspace_root();
    // Ensure seed exists.
    let seed = root.join("crates/app/seed/portfolio.loro");
    if !seed.exists() {
        build_seed(None)?;
    }

    let status = Command::new("wasm-pack")
        .args([
            "build",
            "crates/app",
            "--target",
            "web",
            "--out-dir",
            "../../pkg",
            "--release",
        ])
        .current_dir(&root)
        .status()
        .map_err(|e| format!("wasm-pack: {e}"))?;
    if !status.success() {
        return Err("wasm-pack build failed".into());
    }

    let js = fs::read_to_string(root.join("pkg/app.js")).map_err(|e| e.to_string())?;
    let wasm = fs::read(root.join("pkg/app_bg.wasm")).map_err(|e| e.to_string())?;
    let css = fs::read_to_string(root.join("web/styles.css")).map_err(|e| e.to_string())?;
    let wasm_b64 = base64_encode(&wasm);

    // Rewrite init to load from inline base64 instead of fetch.
    let inline_js = format!(
        r#"{js}
const __MTL_WASM_B64 = "{wasm_b64}";
function __mtl_b64_to_bytes(b64) {{
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}}
async function __mtl_boot() {{
  const bytes = __mtl_b64_to_bytes(__MTL_WASM_B64);
  // Prefer sync init from inlined bytes (no network fetch).
  initSync({{ module: bytes }});
}}
"#
    );

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Master Task List</title>
<style>
{css}
</style>
</head>
<body>
<div id="app"></div>
<script type="module">
{inline_js}
__mtl_boot().catch(err => {{
  document.body.innerHTML = "<pre>Failed to start: " + String(err) + "</pre>";
  console.error(err);
}});
</script>
</body>
</html>
"#
    );

    let out = root.join("master-task-list.html");
    fs::write(&out, html).map_err(|e| e.to_string())?;
    println!("pack-html: wrote {}", out.display());
    Ok(())
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let mut buf = [0u8; 3];
        for (i, b) in chunk.iter().enumerate() {
            buf[i] = *b;
        }
        let n = ((buf[0] as u32) << 16) | ((buf[1] as u32) << 8) | (buf[2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
