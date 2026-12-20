//! Shared validation and approval support for the theme-source lanes.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "gpui-real")]
use ruviform_ui_gpui::CaptureMeta;
use ruviform_ui_test::ScenarioVerdict;
use ruviform_ui_test::golden::{
    self, BaselineApproval, BaselineStore, CapturePath, ChannelTolerance, DiffPolicy,
    EnvironmentMeta, GoldenComparison, GoldenError, GoldenKey, RgbaImage,
};
use serde::Deserialize;

pub const LIVE_ENV: &str = "AL_THEME_SOURCE_LIVE";
pub const MODE_ENV: &str = "AL_THEME_SOURCE_MODE";
pub const APPROVE_ENV: &str = "AL_THEME_SOURCE_APPROVE";
pub const APPROVED_BY_ENV: &str = "AL_THEME_SOURCE_APPROVED_BY";
pub const APPROVAL_NOTE_ENV: &str = "AL_THEME_SOURCE_APPROVAL_NOTE";
pub const STORY_ID: &str = "al.source.theme";
pub const CASE_ID: &str = "theme-source-real";
pub const SCENARIO_ID: &str = "al.source.theme";
pub const GOLDEN_REVISION: &str = "al-source-v1";
pub const PRINTWINDOW_BACKEND: &str = "win32-printwindow";
pub const BITBLT_SCREEN_BACKEND: &str = "win32-bitblt-screen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn theme_name(self) -> String {
        format!("audiolens-{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureScope {
    TargetClient,
    ScreenFallback,
    Unknown,
}

/// capture metadata のうち golden 判定に必要な値。実 window を必要とせず
/// 純粋 test が同じ判定へ fixture を注入できるよう独立させる。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameFacts {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub backend: &'static str,
    pub scope: CaptureScope,
}

impl FrameFacts {
    #[cfg(feature = "gpui-real")]
    pub fn measured(meta: CaptureMeta) -> Self {
        let scope = match meta.backend {
            PRINTWINDOW_BACKEND => CaptureScope::TargetClient,
            BITBLT_SCREEN_BACKEND => CaptureScope::ScreenFallback,
            _ => CaptureScope::Unknown,
        };
        Self {
            width: meta.width,
            height: meta.height,
            scale_factor: meta.scale_factor,
            backend: meta.backend,
            scope,
        }
    }
}

pub struct ValidCapture {
    pub key: GoldenKey,
    pub environment: EnvironmentMeta,
}

pub enum CaptureValidation {
    Valid(Box<ValidCapture>),
    Unsupported { reason: String },
    Fail { reason: String },
}

#[derive(Debug)]
pub enum CaptureEvaluation {
    Compared(Box<GoldenComparison>),
    Unsupported { reason: String },
    Fail { reason: String },
}

pub fn strict_policy() -> DiffPolicy {
    DiffPolicy {
        channel_tolerance: ChannelTolerance::uniform(0),
        mask: Vec::new(),
    }
}

pub fn key_for_mode(mode: ThemeMode, scale_factor: f64) -> GoldenKey {
    GoldenKey {
        story_id: STORY_ID.to_string(),
        theme: mode.theme_name(),
        state: "idle".to_string(),
        driver_class: PRINTWINDOW_BACKEND.to_string(),
        os_class: "windows".to_string(),
        gpu_class: None,
        scale_factor,
        font_class: None,
        revision: GOLDEN_REVISION.to_string(),
    }
}

pub fn key_matches_mode(key: &GoldenKey, mode: ThemeMode) -> bool {
    key.theme == mode.theme_name()
}

pub fn ruviform_lock_revision() -> String {
    const LOCK: &str = include_str!("../../../../Cargo.lock");
    LOCK.lines()
        .find_map(|line| {
            line.strip_prefix("source = \"git+https://github.com/scarecrow173/ruviform.git#")?
                .strip_suffix('"')
                .map(str::to_string)
        })
        .expect("Cargo.lock pins the ruviform revision")
}

pub fn environment(meta: FrameFacts) -> EnvironmentMeta {
    EnvironmentMeta {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_version: None,
        backend: meta.backend.to_string(),
        backend_detail: Some(format!(
            "gpui real window OsCapturedFrame backend = {}",
            meta.backend
        )),
        gpu: None,
        scale_factor: meta.scale_factor,
        font_set: None,
        capture: CapturePath::RealWindow,
        ruviform_revision: ruviform_lock_revision(),
        tool_revision: repo_sha(),
    }
}

/// capture metadata・frame・選択 mode の純粋判定。画像 file や実 window を
/// 必要とせず、不可 backend・fallback 画像素性・寸法/scale 不整合を
/// 比較前に拒否する。
pub fn validate_capture(
    meta: Option<FrameFacts>,
    frame: &RgbaImage,
    mode: ThemeMode,
) -> CaptureValidation {
    let Some(meta) = meta else {
        return CaptureValidation::Fail {
            reason: "capture_metadata_missing".to_string(),
        };
    };
    if !meta.scale_factor.is_finite() || meta.scale_factor <= 0.0 {
        return CaptureValidation::Fail {
            reason: format!("capture_scale_invalid: {}", meta.scale_factor),
        };
    }
    if meta.width == 0 || meta.height == 0 {
        return CaptureValidation::Fail {
            reason: format!("capture_metadata_zero_size: {}x{}", meta.width, meta.height),
        };
    }
    if meta.width != frame.width() || meta.height != frame.height() {
        return CaptureValidation::Fail {
            reason: format!(
                "capture_dimensions_mismatch: metadata {}x{} frame {}x{}",
                meta.width,
                meta.height,
                frame.width(),
                frame.height()
            ),
        };
    }
    if frame.pixel_count() == 0 {
        return CaptureValidation::Fail {
            reason: "captured frame carried no pixels".to_string(),
        };
    }
    if meta.backend == BITBLT_SCREEN_BACKEND || meta.scope == CaptureScope::ScreenFallback {
        return CaptureValidation::Unsupported {
            reason: "screen_fallback_capture_prohibited".to_string(),
        };
    }
    if meta.backend != PRINTWINDOW_BACKEND || meta.scope != CaptureScope::TargetClient {
        return CaptureValidation::Unsupported {
            reason: format!("unknown_or_non_client_capture_backend: {}", meta.backend),
        };
    }

    let key = key_for_mode(mode, meta.scale_factor);
    if !key_matches_mode(&key, mode) {
        return CaptureValidation::Fail {
            reason: format!("key_mode_mismatch: {} != {}", key.theme, mode.as_str()),
        };
    }
    CaptureValidation::Valid(Box::new(ValidCapture {
        key,
        environment: environment(meta),
    }))
}

pub fn blocked_comparison(
    key: &GoldenKey,
    environment: Option<&EnvironmentMeta>,
    reason: &str,
    detail: String,
) -> GoldenComparison {
    GoldenComparison {
        report: golden::blocked(key, environment, reason, detail),
        diff_image: None,
    }
}

/// validated capture を承認済み baseline と比較する。未承認 baseline は
/// 比較へ進まず `blocked`、store/codec の不整合は harness error として返す。
pub fn evaluate_capture(
    mode: ThemeMode,
    meta: Option<FrameFacts>,
    frame: &RgbaImage,
    store: &BaselineStore,
) -> Result<CaptureEvaluation, GoldenError> {
    let valid = match validate_capture(meta, frame, mode) {
        CaptureValidation::Valid(valid) => valid,
        CaptureValidation::Unsupported { reason } => {
            return Ok(CaptureEvaluation::Unsupported { reason });
        }
        CaptureValidation::Fail { reason } => {
            return Ok(CaptureEvaluation::Fail { reason });
        }
    };

    if let Some(baseline) = store.read(&valid.key)?
        && baseline.sidecar.approval.is_none()
    {
        return Ok(CaptureEvaluation::Compared(Box::new(blocked_comparison(
            &valid.key,
            Some(&valid.environment),
            "baseline_unapproved",
            "baseline exists without an approval record".to_string(),
        ))));
    }

    let comparison = store.compare(&valid.key, frame, Some(&valid.environment))?;
    Ok(CaptureEvaluation::Compared(Box::new(comparison)))
}

/// This lane is green only when the real-window scenario actually reached
/// and passed the golden comparison. `blocked`, `unsupported`, and `not_run`
/// are evidence-bearing negative outcomes, never a successful test outcome.
pub fn require_scenario_pass(verdict: ScenarioVerdict) -> Result<(), String> {
    match verdict {
        ScenarioVerdict::Pass => Ok(()),
        verdict => Err(format!(
            "theme source real comparison must reach exactly pass, got {}",
            verdict.as_str()
        )),
    }
}

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root canonicalizes")
}

pub fn evidence_root() -> PathBuf {
    workspace_root().join("evidence/al464/theme-source")
}

pub fn baseline_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/theme-source")
}

pub fn repo_sha() -> Option<String> {
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(workspace_root())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty())
}

/// approval の repo_sha を意味ある provenance にするため、commit 済み
/// head だけでなく未コミット変更の不在も要求する。ignored evidence は
/// `git status --porcelain` に現れないため、candidate staging 自体は
/// この検査を汚さない。
pub fn ensure_clean_worktree(worktree_root: &Path) -> Result<(), String> {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(worktree_root)
        .output()
        .map_err(|error| format!("inspect worktree cleanliness: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "inspect worktree cleanliness: git exited with {}",
            output.status
        ));
    }
    let status = String::from_utf8(output.stdout)
        .map_err(|error| format!("decode git status output: {error}"))?;
    if status.trim().is_empty() {
        Ok(())
    } else {
        Err(format!(
            "approval requires a clean worktree; uncommitted changes:\n{status}"
        ))
    }
}
#[derive(Deserialize)]
pub struct CandidateKeySidecar {
    pub key: GoldenKey,
}

pub fn discover_staged_candidate_key(
    candidate_mode_root: &Path,
    mode: ThemeMode,
) -> Result<GoldenKey, String> {
    let dir = candidate_mode_root
        .join(STORY_ID)
        .join(mode.theme_name())
        .join("idle");
    let entries = std::fs::read_dir(&dir)
        .map_err(|error| format!("staged candidate directory {}: {error}", dir.display()))?;
    let mut sidecars = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("read staged candidate directory {}: {error}", dir.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            sidecars.push(path);
        }
    }
    sidecars.sort();
    if sidecars.len() != 1 {
        return Err(format!(
            "staged candidate must be exactly one sidecar for {}, found {}",
            mode.as_str(),
            sidecars.len()
        ));
    }
    let path = &sidecars[0];
    let bytes = std::fs::read(path)
        .map_err(|error| format!("read candidate sidecar {}: {error}", path.display()))?;
    let parsed: CandidateKeySidecar = serde_json::from_slice(&bytes)
        .map_err(|error| format!("parse candidate sidecar {}: {error}", path.display()))?;
    let key = parsed.key;
    if !key.scale_factor.is_finite() || key.scale_factor <= 0.0 {
        return Err(format!(
            "candidate key scale is invalid: {}",
            key.scale_factor
        ));
    }
    let expected = key_for_mode(mode, key.scale_factor);
    if key.canonical() != expected.canonical() {
        return Err(format!(
            "candidate key mismatch: expected {}, found {}",
            expected.canonical(),
            key.canonical()
        ));
    }
    Ok(key)
}

pub fn validate_candidate_for_approval(
    candidate: &golden::Baseline,
    expected_key: &GoldenKey,
    mode: ThemeMode,
    expected_repo_sha: &str,
) -> Result<(), String> {
    if candidate.sidecar.approval.is_some() {
        return Err("staged candidate already carries an approval record".to_string());
    }
    if candidate.sidecar.key.canonical() != expected_key.canonical() {
        return Err(format!(
            "staged candidate key mismatch: expected {}, found {}",
            expected_key.canonical(),
            candidate.sidecar.key.canonical()
        ));
    }
    if candidate.sidecar.policy != strict_policy() {
        return Err("staged candidate policy is not the strict zero-tolerance policy".to_string());
    }
    let environment = candidate
        .sidecar
        .environment
        .as_ref()
        .ok_or_else(|| "staged candidate lacks capture environment metadata".to_string())?;
    if environment.backend != PRINTWINDOW_BACKEND || environment.capture != CapturePath::RealWindow
    {
        return Err(format!(
            "staged candidate capture path is not validated printwindow real-window capture: {}",
            environment.backend
        ));
    }
    let candidate_sha = environment
        .tool_revision
        .as_deref()
        .ok_or_else(|| "staged candidate lacks the capture checkout repo_sha".to_string())?;
    if candidate_sha != expected_repo_sha {
        return Err(format!(
            "stale staged candidate repo_sha: candidate {candidate_sha}, current {expected_repo_sha}"
        ));
    }

    // Re-run the same structural validation used before live comparison.
    // The store already authenticates the candidate bytes; this second check
    // makes the lane's mode/backend/scope/scale/dimension contract an explicit
    // approval condition rather than an assumption about the staging writer.
    let facts = FrameFacts {
        width: candidate.sidecar.image.width,
        height: candidate.sidecar.image.height,
        scale_factor: environment.scale_factor,
        backend: PRINTWINDOW_BACKEND,
        scope: CaptureScope::TargetClient,
    };
    match validate_capture(Some(facts), &candidate.image, mode) {
        CaptureValidation::Valid(valid) if valid.key.canonical() == expected_key.canonical() => {
            Ok(())
        }
        CaptureValidation::Valid(valid) => Err(format!(
            "staged candidate validation key mismatch: expected {}, found {}",
            expected_key.canonical(),
            valid.key.canonical()
        )),
        CaptureValidation::Unsupported { reason } => Err(format!(
            "staged candidate is structurally unsupported: {reason}"
        )),
        CaptureValidation::Fail { reason } => Err(format!(
            "staged candidate fails structural validation: {reason}"
        )),
    }
}

/// The approval metadata is intentionally allowed to differ after promotion;
/// every artifact-level fact validated before promotion must be byte-for-byte
/// or field-for-field identical when the promoted baseline is read back.
pub fn promoted_baseline_matches_candidate(
    candidate: &golden::Baseline,
    persisted: &golden::Baseline,
) -> Result<(), String> {
    if persisted.sidecar.key.canonical() != candidate.sidecar.key.canonical() {
        return Err("promoted baseline key differs from the validated candidate".to_string());
    }
    if persisted.image.width() != candidate.image.width()
        || persisted.image.height() != candidate.image.height()
        || persisted.image.pixels() != candidate.image.pixels()
    {
        return Err("promoted baseline pixels differ from the validated candidate".to_string());
    }
    if persisted.sidecar.policy != candidate.sidecar.policy {
        return Err("promoted baseline policy differs from the validated candidate".to_string());
    }
    if persisted.sidecar.environment != candidate.sidecar.environment {
        return Err(
            "promoted baseline environment differs from the validated candidate".to_string(),
        );
    }
    for (label, promoted, staged) in [
        (
            "width",
            persisted.sidecar.image.width as u64,
            candidate.sidecar.image.width as u64,
        ),
        (
            "height",
            persisted.sidecar.image.height as u64,
            candidate.sidecar.image.height as u64,
        ),
        (
            "png_bytes",
            persisted.sidecar.image.png_bytes,
            candidate.sidecar.image.png_bytes,
        ),
    ] {
        if promoted != staged {
            return Err(format!(
                "promoted baseline image metadata {label} differs from the validated candidate"
            ));
        }
    }
    if persisted.sidecar.image.pixel_fingerprint != candidate.sidecar.image.pixel_fingerprint {
        return Err(
            "promoted baseline pixel fingerprint differs from the validated candidate".to_string(),
        );
    }
    Ok(())
}

pub fn promote_staged_candidate(
    candidate_mode_root: &Path,
    baseline_root: &Path,
    mode: ThemeMode,
    approval: BaselineApproval,
    expected_repo_sha: &str,
) -> Result<PathBuf, String> {
    promote_staged_candidate_in_worktree(
        candidate_mode_root,
        baseline_root,
        mode,
        approval,
        expected_repo_sha,
        &workspace_root(),
    )
}

pub(crate) struct ValidatedStagedCandidate {
    candidate_mode_root: PathBuf,
    key: GoldenKey,
    candidate: golden::Baseline,
}

pub(crate) fn validate_staged_candidate_for_promotion(
    candidate_mode_root: &Path,
    mode: ThemeMode,
    expected_repo_sha: &str,
) -> Result<ValidatedStagedCandidate, String> {
    let key = discover_staged_candidate_key(candidate_mode_root, mode)?;
    let candidate_store = BaselineStore::new(candidate_mode_root);
    let candidate = candidate_store
        .read(&key)
        .map_err(|error| format!("validate staged candidate through the store: {error}"))?
        .ok_or_else(|| "staged candidate disappeared before promotion".to_string())?;
    validate_candidate_for_approval(&candidate, &key, mode, expected_repo_sha)?;
    Ok(ValidatedStagedCandidate {
        candidate_mode_root: candidate_mode_root.to_path_buf(),
        key,
        candidate,
    })
}

pub(crate) struct BaselineArtifactSnapshot {
    png_path: PathBuf,
    sidecar_path: PathBuf,
    png_bytes: Option<Vec<u8>>,
    sidecar_bytes: Option<Vec<u8>>,
}

impl BaselineArtifactSnapshot {
    pub(crate) fn capture(store: &BaselineStore, key: &GoldenKey) -> Result<Self, String> {
        let (png_path, sidecar_path) = store.paths(key);
        Ok(Self {
            png_bytes: read_optional_artifact(&png_path)?,
            sidecar_bytes: read_optional_artifact(&sidecar_path)?,
            png_path,
            sidecar_path,
        })
    }
}

#[derive(Debug)]
struct ArtifactRollbackPlan {
    destination: PathBuf,
    restore_temp: PathBuf,
    has_restore: bool,
}

#[derive(Debug)]
pub(crate) struct PreparedBaselineRollback {
    parent: PathBuf,
    png: ArtifactRollbackPlan,
    sidecar: ArtifactRollbackPlan,
    superseded_png_temp: PathBuf,
}

impl PreparedBaselineRollback {
    fn discard(self) {
        for plan in [&self.png, &self.sidecar] {
            if plan.has_restore {
                let _ = std::fs::remove_file(&plan.restore_temp);
            }
        }
    }

    /// Publish uses renames only after every replacement byte has been written
    /// and synced. The png is withdrawn first and restored last, so a crash in
    /// the residual multi-rename window leaves no active png rather than a
    /// mixed png/sidecar generation. That missing-baseline state is still a
    /// rollback interruption and is reported when observed; eliminating it
    /// completely would require generation indirection in the store format.
    fn publish(self) -> Result<(), String> {
        let mut errors = Vec::new();
        let png_withdrawn = match rename_if_exists(
            &self.png.destination,
            &self.superseded_png_temp,
            "withdraw promoted baseline png",
        ) {
            Ok(()) => true,
            Err(error) => {
                errors.push(error);
                false
            }
        };

        if png_withdrawn {
            let sidecar_ready = if self.sidecar.has_restore {
                match rename_required(
                    &self.sidecar.restore_temp,
                    &self.sidecar.destination,
                    "publish restored baseline sidecar",
                ) {
                    Ok(()) => true,
                    Err(error) => {
                        errors.push(error);
                        false
                    }
                }
            } else {
                match remove_if_exists(
                    &self.sidecar.destination,
                    "remove promoted baseline sidecar",
                ) {
                    Ok(()) => true,
                    Err(error) => {
                        errors.push(error);
                        false
                    }
                }
            };

            if self.png.has_restore {
                if sidecar_ready {
                    if let Err(error) = rename_required(
                        &self.png.restore_temp,
                        &self.png.destination,
                        "publish restored baseline png",
                    ) {
                        errors.push(error);
                    }
                } else {
                    errors.push(
                        "rollback did not publish the baseline png because the sidecar state is not consistent"
                            .to_string(),
                    );
                }
            }
        }

        if errors.is_empty() {
            let _ = std::fs::remove_file(&self.superseded_png_temp);
            if self.parent.exists()
                && let Err(error) = sync_directory(&self.parent)
            {
                errors.push(error);
            }
            if !self.png.has_restore && !self.sidecar.has_restore {
                remove_empty_dir_chain(&self.parent);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}

fn read_optional_artifact(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!(
            "read baseline artifact {}: {error}",
            path.display()
        )),
    }
}

fn rollback_temp_path(path: &Path, kind: &str, operation: u64) -> PathBuf {
    let file_name = path
        .file_name()
        .expect("baseline artifact path has a file name")
        .to_string_lossy();
    path.with_file_name(format!(
        "{file_name}.rollback-{kind}-{}-{operation}",
        std::process::id()
    ))
}

pub(crate) fn prepare_baseline_rollback_with_writer(
    snapshot: &BaselineArtifactSnapshot,
    mut write: impl FnMut(&Path, &[u8]) -> Result<(), String>,
) -> Result<PreparedBaselineRollback, String> {
    static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);
    let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
    let parent = snapshot
        .png_path
        .parent()
        .ok_or_else(|| "baseline png path has no parent directory".to_string())?
        .to_path_buf();
    if snapshot.sidecar_path.parent() != Some(parent.as_path()) {
        return Err("baseline png and sidecar are not in the same directory".to_string());
    }
    let png = ArtifactRollbackPlan {
        destination: snapshot.png_path.clone(),
        restore_temp: rollback_temp_path(&snapshot.png_path, "restore-png", operation),
        has_restore: snapshot.png_bytes.is_some(),
    };
    let sidecar = ArtifactRollbackPlan {
        destination: snapshot.sidecar_path.clone(),
        restore_temp: rollback_temp_path(&snapshot.sidecar_path, "restore-sidecar", operation),
        has_restore: snapshot.sidecar_bytes.is_some(),
    };
    let superseded_png_temp = rollback_temp_path(&snapshot.png_path, "superseded-png", operation);
    let needs_staging = png.has_restore || sidecar.has_restore;
    let mut staged_paths = Vec::new();
    if needs_staging && let Err(error) = std::fs::create_dir_all(&parent) {
        return Err(format!(
            "create rollback staging directory {}: {error}",
            parent.display()
        ));
    }
    for (plan, bytes) in [
        (&png, snapshot.png_bytes.as_deref()),
        (&sidecar, snapshot.sidecar_bytes.as_deref()),
    ] {
        if let Some(bytes) = bytes {
            staged_paths.push(plan.restore_temp.clone());
            if let Err(error) = write(&plan.restore_temp, bytes) {
                cleanup_staged_restore_files(&staged_paths);
                return Err(error);
            }
        }
    }
    if needs_staging && let Err(error) = sync_directory(&parent) {
        cleanup_staged_restore_files(&staged_paths);
        return Err(error);
    }
    Ok(PreparedBaselineRollback {
        parent,
        png,
        sidecar,
        superseded_png_temp,
    })
}

fn cleanup_staged_restore_files(paths: &[PathBuf]) {
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

fn write_synced_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write_result = (|| {
        let mut file = std::fs::File::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(path);
        return Err(format!(
            "stage rollback artifact {}: {error}",
            path.display()
        ));
    }
    Ok(())
}

fn rename_if_exists(source: &Path, destination: &Path, action: &str) -> Result<(), String> {
    match std::fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "{action}: {} -> {}: {error}",
            source.display(),
            destination.display()
        )),
    }
}

fn remove_if_exists(path: &Path, action: &str) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("{action}: {}: {error}", path.display())),
    }
}

fn rename_required(source: &Path, destination: &Path, action: &str) -> Result<(), String> {
    std::fs::rename(source, destination).map_err(|error| {
        format!(
            "{action}: {} -> {}: {error}",
            source.display(),
            destination.display()
        )
    })
}

#[cfg(windows)]
fn sync_directory_io(path: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?
        .sync_all()
}

#[cfg(not(windows))]
fn sync_directory_io(path: &Path) -> std::io::Result<()> {
    std::fs::File::open(path)?.sync_all()
}

fn sync_directory(path: &Path) -> Result<(), String> {
    sync_directory_io(path)
        .map_err(|error| format!("sync rollback directory {}: {error}", path.display()))
}

fn remove_empty_dir_chain(state_dir: &Path) {
    let mut current = Some(state_dir);
    for _ in 0..3 {
        let Some(dir) = current else { break };
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
        current = dir.parent();
    }
}

pub(crate) fn promote_validated_staged_candidate(
    validated: &ValidatedStagedCandidate,
    baseline_root: &Path,
    approval: &BaselineApproval,
) -> Result<PathBuf, String> {
    promote_validated_staged_candidate_with_rollback_writer(
        validated,
        baseline_root,
        approval,
        write_synced_artifact,
    )
}

pub(crate) fn promote_validated_staged_candidate_with_rollback_writer(
    validated: &ValidatedStagedCandidate,
    baseline_root: &Path,
    approval: &BaselineApproval,
    write: impl FnMut(&Path, &[u8]) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let baseline_store = BaselineStore::new(baseline_root);
    let snapshot = BaselineArtifactSnapshot::capture(&baseline_store, &validated.key)?;
    let rollback = prepare_baseline_rollback_with_writer(&snapshot, write)
        .map_err(|error| format!("prepare baseline rollback: {error}"))?;
    let result = (|| {
        baseline_store
            .promote(&validated.candidate_mode_root, &validated.key, approval)
            .map_err(|error| format!("promote staged candidate through the store: {error}"))?;
        let persisted = baseline_store
            .read(&validated.key)
            .map_err(|error| format!("validate promoted baseline through the store: {error}"))?
            .ok_or_else(|| "promoted baseline is missing after promotion".to_string())?;
        promoted_baseline_matches_candidate(&validated.candidate, &persisted)?;
        if persisted.sidecar.approval.as_ref() != Some(approval) {
            return Err(
                "promoted baseline approval metadata does not match the request".to_string(),
            );
        }
        Ok(baseline_store.paths(&validated.key).0)
    })();
    match result {
        Ok(path) => {
            rollback.discard();
            Ok(path)
        }
        Err(error) => match rollback.publish() {
            Ok(()) => Err(format!(
                "{error}; promoted baseline artifact was rolled back"
            )),
            Err(rollback_error) => Err(format!(
                "{error}; promoted baseline rollback failed: {rollback_error}"
            )),
        },
    }
}

pub fn promote_staged_candidate_in_worktree(
    candidate_mode_root: &Path,
    baseline_root: &Path,
    mode: ThemeMode,
    approval: BaselineApproval,
    expected_repo_sha: &str,
    worktree_root: &Path,
) -> Result<PathBuf, String> {
    if approval.approved_by.trim().is_empty() {
        return Err(format!("{APPROVED_BY_ENV} must not be empty"));
    }
    if expected_repo_sha.trim().is_empty() {
        return Err("current checkout repo_sha is required".to_string());
    }
    ensure_clean_worktree(worktree_root)?;
    let validated =
        validate_staged_candidate_for_promotion(candidate_mode_root, mode, expected_repo_sha)?;
    promote_validated_staged_candidate(&validated, baseline_root, &approval)
}

pub fn strict_mode() -> ThemeMode {
    let raw = std::env::var(MODE_ENV)
        .unwrap_or_else(|_| panic!("set {MODE_ENV}=light or {MODE_ENV}=dark explicitly"));
    ThemeMode::parse(&raw)
        .unwrap_or_else(|| panic!("{MODE_ENV} must be exactly 'light' or 'dark', got {raw:?}"))
}

pub fn strict_live_mode() -> ThemeMode {
    assert_eq!(
        std::env::var(LIVE_ENV).as_deref(),
        Ok("1"),
        "set {LIVE_ENV}=1 explicitly for the interactive Windows lane"
    );
    strict_mode()
}

pub fn approval_from_env() -> BaselineApproval {
    let approved_by = std::env::var(APPROVED_BY_ENV)
        .unwrap_or_else(|_| panic!("set {APPROVED_BY_ENV} to the operator identity"))
        .trim()
        .to_string();
    assert!(
        !approved_by.is_empty(),
        "{APPROVED_BY_ENV} must not be empty"
    );
    let note = std::env::var(APPROVAL_NOTE_ENV)
        .ok()
        .map(|note| note.trim().to_string())
        .filter(|note| !note.is_empty());
    BaselineApproval { approved_by, note }
}
