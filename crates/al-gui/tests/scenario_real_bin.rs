//! `al-gui-real-scenario` test-only bin の headless 回帰 test。
//!
//! `gpui-real` feature 有効時のみ compile され、`--blocked-probe`
//! の決定的 JSONL・引数検証・fail-closed 記録形状を検査する。
//! catalog の件数・id の独立 pin は feature なしで canonical lane に
//! 実行される `scenario_real.rs` が持つ。この file は bin の外部
//! 契約だけを検査し、実 window を開かない。

#![cfg(feature = "gpui-real")]

use std::path::PathBuf;
use std::process::Command;

use al_testkit::temp::TempDir;
use serde_json::Value;

#[allow(dead_code)]
#[path = "common/scenario_catalog.rs"]
mod scenario_catalog;

use scenario_catalog::{EXPECTED_SCENARIO_CASE_COUNT, SCENARIO_CATALOG};

/// `gpui-real` feature 指定時に Cargo が供給する test-only bin の
/// 絶対 path。`required-features` を満たすため feature 有効な
/// test build では必ず存在する。
const BIN: &str = env!("CARGO_BIN_EXE_al-gui-real-scenario");

struct RunOutput {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run_bin(args: &[&str]) -> RunOutput {
    let output = Command::new(BIN)
        .args(args)
        .output()
        .expect("al-gui-real-scenario binary executes");
    RunOutput {
        success: output.status.success(),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn jsonl(path: &PathBuf) -> Vec<Value> {
    std::fs::read_to_string(path)
        .expect("jsonl output readable")
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is JSON"))
        .collect()
}

#[test]
fn blocked_probe_emits_fail_closed_notrun_jsonl() {
    let dir = TempDir::new("al219-blocked-probe");
    let out = dir.join("blocked.jsonl");
    let run = run_bin(&["--blocked-probe", "--out", out.to_str().expect("utf8 path")]);
    assert!(
        run.success,
        "blocked-probe must exit 0; stderr: {}",
        run.stderr
    );

    let records = jsonl(&out);
    assert_eq!(
        records.len(),
        EXPECTED_SCENARIO_CASE_COUNT + 1,
        "run header + cases"
    );

    let header = &records[0];
    assert_eq!(header["type"], "run");
    assert_eq!(header["run_id"], "al219-gui-real-e2e");
    assert_eq!(header["lane"], "test-ui-gpui-real-headless");

    for record in &records[1..] {
        assert_eq!(record["type"], "case");
        assert_eq!(record["driver"], "real-os");
        assert_eq!(record["verdict"], "not_run");
        assert_eq!(record["observed"]["observed"], "environment_blocked");
        // blocked 記録は実環境を主張しない — `real-window` を名乗る
        // のは実 session が走った場合のみ。
        assert_ne!(
            record["environment"]["environment_kind"], "real-window",
            "blocked record must not claim real-window: {record}"
        );
        assert!(record["scenario"].is_string());
        assert!(record["case"].is_string());
        assert!(record["required"].is_array());
    }
}

#[test]
fn blocked_probe_stdout_matches_file_output_shape() {
    let run = run_bin(&["--blocked-probe"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let records: Vec<Value> = run
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("stdout line is JSON"))
        .collect();
    assert_eq!(records.len(), EXPECTED_SCENARIO_CASE_COUNT + 1);
    assert!(records[1..].iter().all(|r| r["verdict"] == "not_run"));
}

#[test]
fn unknown_argument_exits_2() {
    let run = run_bin(&["--bogus"]);
    assert_eq!(run.code, Some(2));
    assert!(!run.success);
}

#[test]
fn out_without_path_exits_2() {
    let run = run_bin(&["--out"]);
    assert_eq!(run.code, Some(2));
    assert!(!run.success);
}

#[test]
fn out_requires_a_nonempty_path_not_a_flag() {
    let dir = TempDir::new("al219-out-flag");
    for value in ["--blocked-probe", "--out", "--bogus", "", "-file"] {
        // Keep a separate leading probe flag so even a parser regression
        // cannot start the live lane. Isolate any unintended file writes.
        let run = Command::new(BIN)
            .current_dir(&dir)
            .args(["--blocked-probe", "--out", value])
            .output()
            .expect("run blocked probe");
        assert_eq!(run.status.code(), Some(2), "value={value:?}");
        assert_eq!(run.stdout, [] as [u8; 0]);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

    let run = Command::new(BIN)
        .current_dir(&dir)
        .args(["--blocked-probe", "--out", "./-file"])
        .output()
        .expect("qualified output path");
    assert!(run.status.success());
    assert_eq!(
        jsonl(&dir.join("-file")).len(),
        EXPECTED_SCENARIO_CASE_COUNT + 1
    );
}

#[test]
fn blocked_probe_output_matches_shared_catalog_order() {
    let dir = TempDir::new("al219-catalog");
    let out = dir.join("catalog.jsonl");
    let run = run_bin(&["--blocked-probe", "--out", out.to_str().expect("utf8 path")]);
    assert!(run.success);
    let records = jsonl(&out);
    let cases: Vec<(&str, &str)> = records[1..]
        .iter()
        .map(|r| {
            (
                r["scenario"].as_str().expect("scenario"),
                r["case"].as_str().expect("case"),
            )
        })
        .collect();
    let catalog: Vec<(&str, &str)> = SCENARIO_CATALOG
        .iter()
        .map(|case| (case.scenario, case.case))
        .collect();
    assert_eq!(cases, catalog);
}
