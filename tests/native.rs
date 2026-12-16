//! End-to-end checks for a machine with the local Lean toolchain.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

#[test]
#[ignore = "requires Lean and leanc on PATH"]
fn lower_and_build_checked_program() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("retry.spec.json");
    let mut doc: Value = serde_json::from_str(include_str!("../examples/retry.spec.json")).unwrap();
    let write = |doc: &Value| fs::write(&path, doc.to_string()).unwrap();
    write(&doc);
    let run = |flag: &str| {
        Command::new(env!("CARGO_BIN_EXE_endo"))
            .arg("spec")
            .arg(&path)
            .arg(flag)
            .output()
            .unwrap()
    };
    let product = |flag: &str| {
        let result = run(flag);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        PathBuf::from(String::from_utf8(result.stdout).unwrap().trim())
    };
    let c = product("--lower");
    let bin = product("--build");
    let dir = bin.parent().unwrap();
    assert_eq!(fs::read(&c).unwrap(), fs::read(dir.join("Main.c")).unwrap());
    let receipt: Value =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(receipt["linked_theorems"].as_array().unwrap().len(), 6);
    assert_eq!(receipt["open"], serde_json::json!([]));
    let lean = dir.join("Main.lean");
    for (args, code, text) in [
        (vec!["0"], 0, "retry"),
        (vec!["2"], 0, "retry"),
        (vec!["3"], 0, "stop"),
        (vec!["18446744073709551616"], 0, "stop"),
        (vec!["--table"], 0, "[true,true,true,false]"),
        (vec!["--help"], 0, "Usage:"),
        (vec!["-1"], 2, "Usage:"),
        (vec![], 2, "Usage:"),
        (vec!["1", "2"], 2, "Usage:"),
    ] {
        let native = Command::new(&bin).args(&args).output().unwrap();
        let reference = Command::new("lean")
            .arg("--run")
            .arg(&lean)
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(native.status.code(), Some(code), "{args:?}");
        assert_eq!(native.status, reference.status, "{args:?}");
        assert_eq!(native.stdout, reference.stdout, "{args:?}");
        assert_eq!(native.stderr, reference.stderr, "{args:?}");
        assert!(String::from_utf8_lossy(if code == 0 {
            &native.stdout
        } else {
            &native.stderr
        })
        .starts_with(text));
    }
    let source = doc["lean"].as_str().unwrap().to_owned();
    doc["lean"] = source.split("def main").next().unwrap().into();
    write(&doc);
    assert!(product("--lower").is_file());
    assert!(!run("--build").status.success());
    doc["lean"] = source
        .replace("decide (used < 3)", "decide (used < 4)")
        .into();
    write(&doc);
    let failed = run("--lower");
    assert!(!failed.status.success() && failed.stdout.is_empty());
    assert!(bin.is_file());
}
