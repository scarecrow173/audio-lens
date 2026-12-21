//! `al-gui`: Ruviform GUI host 上の AudioLens GUI アプリケーション。
//!
//! thin presentation 層。`ruviform_ui::Service` 実装
//! ([`service::AlGuiService`])が IPC op を `al-service` の
//! Job/Dataset サービスへ橋渡しする。永続・解析ロジックは
//! ここに置かない。
//!
//! デフォルト feature は headless(lib + op 層のみ)。`gpui`
//! feature で `ruviform-ui-gpui` の GPUI composition root
//! binary `al-desktop` が有効になる(Issue #166 AL-G1)。
//! `desktop`/`theme`/`preferences`/`view` は backend に属さない
//! driver-neutral 層。旧 `webview` feature の wry/tao host
//! binary `al-gui` と埋め込み asset 層は Issue #189 で撤去済み。

// CI qualification only: exercise al-gui's adaptive scope without changing behavior.
pub mod command;
pub mod desktop;
pub mod job_create_draft;
pub mod preferences;
pub mod service;
pub mod theme;
pub mod timeline;
pub mod view;

pub use desktop::{DesktopPolicy, DesktopSession};
pub use service::AlGuiService;
pub use timeline::TimelineNavigation;
