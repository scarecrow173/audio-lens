//! `al-desktop`: AudioLens native desktop composition root
//! (Issue #166 AL-G1/AL-G3/AL-G4)。
//!
//! この binary のみが GPUI 型を持つ。`DesktopSession` は
//! driver-neutral であり、`GpuiDriver` はここで組み立てる。
//! 使い方: `cargo run -p al-gui --features gpui --bin al-desktop -- [<base-dir> [<job-id>]]`
//! `base-dir` を省略すると preferences の base_dir を使い、`job-id` は初期選択
//! (省略時は job を選ばない)。Jobs の行選択で Run・Dataset を切り替え、新規ジョブ tab で job を作る。実 OS window が開く。
//! CI では `check-ui-gpui`/`lint-ui-gpui`/`test-ui-gpui` で compile/lint/headless
//! test のみ検証)。

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use al_core::JobId;
use al_gui::desktop::DesktopSession;
use al_gui::preferences::{GuiPreferences, default_path};
use al_gui::service::AlGuiService;
use al_gui::theme::{self, ThemeSelection};
use al_gui::view::desktop::desktop_screen_with_form;
use ruviform_ui::dock::ViewInstanceId;
use ruviform_ui::view::{AttachEpochAllocator, ViewHost, ViewSpec};
use ruviform_ui::{DataRegistry, UiRuntime};
use ruviform_ui_gpui::ViewMount;

/// job drain tick 間隔(webview host と同程度)。
const TICK: Duration = Duration::from_millis(30);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (base_arg, job_arg) = match args.as_slice() {
        [] => (None, None),
        [base] => (Some(base.as_str()), None),
        [base, job] => (Some(base.as_str()), Some(job.as_str())),
        _ => {
            eprintln!("usage: al-desktop [<base-dir> [<job-id>]]");
            return ExitCode::from(2);
        }
    };
    let job = match job_arg.map(JobId::parse).transpose() {
        Ok(job) => job,
        Err(e) => {
            eprintln!("[al-desktop] invalid job id: {e}");
            return ExitCode::from(2);
        }
    };

    let prefs = default_path()
        .map(|p| GuiPreferences::load_or_default(&p))
        .unwrap_or_default();
    let base_dir = base_arg
        .map(PathBuf::from)
        .or_else(|| prefs.base_dir.clone());

    let choice = theme::choose(prefs.theme_mode, theme::resolve);
    for diagnostic in &choice.diagnostics {
        eprintln!("[al-desktop] {diagnostic}");
    }
    let requested = choice.requested;
    let reason = choice
        .diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");

    let mut runtime = UiRuntime::new(DataRegistry::new());
    let service = match &base_dir {
        Some(dir) => AlGuiService::with_base_dir(dir),
        None => AlGuiService::new(),
    };
    if let Err(e) = runtime.register_service(service) {
        eprintln!("[al-desktop] service registration failed: {e}");
        return ExitCode::from(2);
    }

    let host = match mount_host(desktop_screen_with_form(
        base_dir.as_deref(),
        job.as_ref(),
        &al_gui::TimelineNavigation::default(),
        &al_gui::view::job_create::JobCreateProjection::default(),
    )) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("[al-desktop] screen mount failed: {e}");
            return ExitCode::from(2);
        }
    };

    let mut session = DesktopSession::new(runtime);
    session.set_selected_job(job.clone());

    let mut driver = ruviform_ui_gpui::GpuiDriver::new();
    let created = match choice.selection {
        ThemeSelection::Fixed(theme) => {
            let adopted = theme
                .as_ref()
                .map(|theme| theme.mode().to_string())
                .unwrap_or_else(|| "fallback".to_string());
            session.set_fixed_theme(theme.clone());
            driver
                .create_view_window(&prefs.window_spec("AudioLens"), ViewMount { host, theme })
                .map(|window| (window, adopted))
        }
        ThemeSelection::Follow { light, dark } => {
            session.set_appearance_themes(light.clone(), dark.clone());
            driver
                .create_appearance_view_window(
                    &prefs.window_spec("AudioLens"),
                    host,
                    ruviform_ui_gpui::AppearanceThemes { light, dark },
                )
                .map(|window| (window, "system".to_string()))
        }
    };
    let (window, adopted) = match created {
        Ok(w) => w,
        Err(e) => {
            eprintln!("[al-desktop] create view window failed: {e}");
            return ExitCode::from(2);
        }
    };
    if reason.is_empty() {
        eprintln!("[al-desktop] window {window} (mode={requested})");
    } else {
        eprintln!(
            "[al-desktop] window {window} (mode={requested}, adopted={adopted}, reason={reason})"
        );
    }

    let view = driver.clone();
    match driver.run(Some(TICK), move |ev, drv| {
        session.handle(ev, drv);
        if session.take_projection_dirty() {
            let screen = desktop_screen_with_form(
                base_dir.as_deref(),
                session.selected_job(),
                session.timeline(),
                session.job_create_projection(),
            );
            if let Err(e) = view.update_view(window, screen) {
                eprintln!("[al-desktop] view update failed: {e}");
            }
        }
    }) {
        Ok(()) => {
            eprintln!("[al-desktop] exited cleanly");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("[al-desktop] driver exited with error: {e}");
            ExitCode::from(2)
        }
    }
}

fn mount_host(screen: ViewSpec) -> Result<ViewHost, String> {
    let epoch = AttachEpochAllocator::new().mint();
    let mut host = ViewHost::new(ViewInstanceId::new(1).expect("nonzero"), epoch);
    host.mount(screen).map_err(|e| format!("{e:?}"))?;
    host.drain_events();
    Ok(host)
}
