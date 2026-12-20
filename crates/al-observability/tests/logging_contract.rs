//! RollingFile logging contract tests. `init` installs a process-global
//! subscriber, so each behavioral case runs in a fresh child process.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use al_observability::{InitError, LogConfig, LogFormat, init};
use tracing_subscriber::EnvFilter;

const CHILD_ENV: &str = "AL_OBS_LOGGING_CONTRACT_CHILD";
const DIR_ENV: &str = "AL_OBS_LOGGING_CONTRACT_DIR";
static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let unique = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let dir = al_testkit::temp::test_tmp_root().join(format!(
        "al-obs-logging-contract-{tag}-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(
    file_dir: Option<PathBuf>,
    stderr_format: LogFormat,
    file_format: LogFormat,
) -> LogConfig {
    LogConfig {
        filter: EnvFilter::try_new("info").unwrap(),
        stderr_format,
        file_format,
        file_dir,
    }
}

fn run_child(case: &str, dir: &Path) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .arg("child_process_case")
        .arg("--exact")
        .arg("--nocapture")
        .env(CHILD_ENV, case)
        .env(DIR_ENV, dir)
        .output()
        .unwrap()
}

fn log_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with("al.") && name.ends_with(".log"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn is_daily_al_log(name: &str) -> bool {
    let Some(date) = name
        .strip_prefix("al.")
        .and_then(|rest| rest.strip_suffix(".log"))
    else {
        return false;
    };
    date.len() == 10
        && date.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

fn assert_jsonl_shape(body: &str) {
    let lines: Vec<&str> = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(!lines.is_empty(), "JSONL log must not be empty");
    for line in lines {
        let trimmed = line.trim();
        assert!(
            trimmed.starts_with('{') && trimmed.ends_with('}'),
            "not object-shaped JSONL: {line}"
        );
        assert!(trimmed.contains("\"level\""), "JSONL lacks level: {line}");
        assert!(trimmed.contains("\"target\""), "JSONL lacks target: {line}");
    }
}

fn occurrences(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

fn child_write_drain(dir: &Path) {
    let guard = init(config(
        Some(dir.to_path_buf()),
        LogFormat::Text,
        LogFormat::Json,
    ))
    .unwrap();
    {
        let span = tracing::info_span!("contract_close_span", sentinel = "close-sentinel");
        let _entered = span.enter();
        tracing::info!(sentinel = "event-sentinel", "contract event");
    }
    drop(guard);
}

fn child_file_none() {
    let guard = init(config(None, LogFormat::Text, LogFormat::Json)).unwrap();
    tracing::info!("file-none-marker");
    drop(guard);
}

fn child_fault(dir: &Path) {
    let guard = init(config(
        Some(dir.to_path_buf()),
        LogFormat::Text,
        LogFormat::Json,
    ))
    .unwrap();
    tracing::info!("fault-marker");
    drop(guard);
}

fn child_double_init() {
    let first = init(config(None, LogFormat::Text, LogFormat::Json)).unwrap();
    let second = init(config(None, LogFormat::Text, LogFormat::Json));
    assert!(matches!(second, Err(InitError::AlreadyInitialized)));
    drop(first);
}

fn child_independent_format(dir: &Path) {
    let guard = init(config(
        Some(dir.to_path_buf()),
        LogFormat::Json,
        LogFormat::Text,
    ))
    .unwrap();
    tracing::info!("independent-format-marker");
    drop(guard);
}

#[test]
fn child_process_case() {
    let Ok(case) = std::env::var(CHILD_ENV) else {
        return;
    };
    let dir = PathBuf::from(std::env::var(DIR_ENV).unwrap());
    match case.as_str() {
        "write-drain" => child_write_drain(&dir),
        "file-none" => child_file_none(),
        "fault" => child_fault(&dir),
        "double-init" => child_double_init(),
        "independent-format" => child_independent_format(&dir),
        unknown => panic!("unknown child case: {unknown}"),
    }
}

#[test]
fn rolling_file_is_created_and_final_close_is_drained() {
    let root = temp_dir("write-drain");
    let logs = root.join("logs");

    let out = run_child("write-drain", &logs);
    assert!(
        out.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let files = log_files(&logs);
    assert_eq!(files.len(), 1, "expected one rolling log file");
    let name = files[0].file_name().unwrap().to_str().unwrap();
    assert!(
        is_daily_al_log(name),
        "unexpected rolling file name: {name}"
    );
    let body = std::fs::read_to_string(&files[0]).unwrap();
    assert_jsonl_shape(&body);
    assert_eq!(occurrences(&body, "event-sentinel"), 1);
    let close_records = body
        .lines()
        .filter(|line| line.contains("\"message\":\"close\"") && line.contains("close-sentinel"))
        .count();
    assert_eq!(
        close_records, 1,
        "final close record was not drained exactly once"
    );
    assert_eq!(occurrences(&body, "\"time.busy\""), 1);

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn retention_caps_target_files_and_preserves_unrelated_files() {
    let root = temp_dir("retention");
    let logs = root.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    for index in 1..=9 {
        std::fs::write(logs.join(format!("al.2020-01-{index:02}.log")), b"stale\n").unwrap();
    }
    let other_prefix = logs.join("other.2020-01-01.log");
    let other_suffix = logs.join("al.2020-01-01.txt");
    std::fs::write(&other_prefix, b"other-prefix\n").unwrap();
    std::fs::write(&other_suffix, b"other-suffix\n").unwrap();

    let out = run_child("write-drain", &logs);
    assert!(
        out.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let files = log_files(&logs);
    assert!(!files.is_empty(), "fresh rolling file is missing");
    assert!(files.len() <= 7, "retention cap exceeded: {files:?}");
    assert!(files.iter().any(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| !name.starts_with("al.2020-"))
    }));
    assert_eq!(
        std::fs::read_to_string(&other_prefix).unwrap(),
        "other-prefix\n"
    );
    assert_eq!(
        std::fs::read_to_string(&other_suffix).unwrap(),
        "other-suffix\n"
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn file_dir_as_regular_file_degrades_with_one_warning() {
    let root = temp_dir("fault");
    let logs = root.join("logs");
    std::fs::write(&logs, b"sentinel-file\n").unwrap();

    let out = run_child("fault", &logs);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "child failed: {stderr}");
    assert_eq!(
        occurrences(&stderr, "warn: cannot initialize file log sink"),
        1
    );
    assert!(
        stderr.contains("fault-marker"),
        "stderr sink did not continue: {stderr}"
    );
    assert!(logs.is_file(), "regular-file oracle was replaced");
    assert_eq!(std::fs::read_to_string(&logs).unwrap(), "sentinel-file\n");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn file_none_keeps_stderr_without_creating_log_directory() {
    let root = temp_dir("file-none");
    let logs = root.join("logs");

    let out = run_child("file-none", &logs);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "child failed: {stderr}");
    assert!(
        stderr.contains("file-none-marker"),
        "stderr sink did not run: {stderr}"
    );
    assert!(!logs.exists(), "file=None must not create a log directory");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn second_init_is_rejected_in_isolated_process() {
    let root = temp_dir("double-init");
    let out = run_child("double-init", &root);
    assert!(
        out.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn stderr_and_file_formats_are_independent() {
    let root = temp_dir("independent-format");
    let logs = root.join("logs");

    let out = run_child("independent-format", &logs);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "child failed: {stderr}");
    let first_stderr = stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    assert!(
        first_stderr.trim_start().starts_with('{'),
        "stderr did not use JSON: {first_stderr}"
    );

    let files = log_files(&logs);
    assert_eq!(files.len(), 1);
    let body = std::fs::read_to_string(&files[0]).unwrap();
    let first_file = body.lines().next().unwrap_or("");
    assert!(
        !first_file.trim_start().starts_with('{'),
        "file did not use text: {first_file}"
    );
    assert!(body.contains("independent-format-marker"));

    std::fs::remove_dir_all(&root).ok();
}
