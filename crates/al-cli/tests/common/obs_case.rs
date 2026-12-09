use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::Value;

static WRITE_LOCK: Mutex<()> = Mutex::new(());

fn identity_env(name: &str) -> String {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value,
        _ => panic!("{name} must be set when RUVIFORM_OBS_CASE_RESULTS_OUT is set"),
    }
}

pub fn emit_case_result(
    case_id: &str,
    fixture_version: Option<&str>,
    expected: Value,
    observed: Value,
    passed: bool,
) {
    let Ok(out) = std::env::var("RUVIFORM_OBS_CASE_RESULTS_OUT") else {
        return;
    };
    if out.is_empty() {
        panic!("RUVIFORM_OBS_CASE_RESULTS_OUT must not be empty");
    }

    let row = serde_json::json!({
        "kind": "consumer-obs-case-result",
        "schemaVersion": 1,
        "consumer": identity_env("RUVIFORM_OBS_CONSUMER_NAME"),
        "lane_case_id": identity_env("RUVIFORM_OBS_LANE_CASE_ID"),
        "case_id": case_id,
        "oracle": identity_env("RUVIFORM_OBS_ORACLE"),
        "fixture_version": fixture_version,
        "expected": expected,
        "observed": observed,
        "result": if passed { "pass" } else { "fail" },
        "run": {
            "runId": identity_env("RUVIFORM_OBS_RUN_ID"),
            "runAttempt": identity_env("RUVIFORM_OBS_RUN_ATTEMPT"),
        },
        "tuple": {
            "ruviformRev": identity_env("RUVIFORM_OBS_RUVIFORM_REV"),
            "consumerResolvedSha": identity_env("RUVIFORM_OBS_CONSUMER_RESOLVED_SHA"),
            "contract": identity_env("RUVIFORM_OBS_TUPLE_CONTRACT"),
        },
    });
    let line = serde_json::to_string(&row).expect("OBS case result JSON serialization");
    let path = PathBuf::from(out);
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).unwrap_or_else(|error| {
            panic!(
                "failed to create OBS case artifact directory {}: {error}",
                parent.display()
            )
        });
    }

    let _guard = WRITE_LOCK.lock().unwrap();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap_or_else(|error| {
            panic!(
                "failed to open OBS case artifact {}: {error}",
                path.display()
            )
        });
    writeln!(file, "{line}").unwrap_or_else(|error| {
        panic!(
            "failed to write OBS case artifact {}: {error}",
            path.display()
        )
    });
}
