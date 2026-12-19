//! AudioLens product theme (AL-G2)。
//!
//! `theme/base.tokens.json`(primitive 層)と
//! `theme/product.tokens.json`(product 層)を crate 埋め込みし、
//! DTCG 解釈・単位・alias・mode・override の解決は全て
//! ruviform-ui-theme (RF#385) の `TokenDocument`/`ThemeResolver`
//! へ委譲する。独自の token 型・単位・パースは持たない。

use ruviform_ui_theme::{ResolveError, ResolvedTheme, ThemeResolver, TokenDocument, TokenError};

use crate::preferences::ThemeMode;

/// `resolve` が受け付ける mode 名(`GuiPreferences::resolved_mode`
/// と一致させる)。
pub const MODES: &[&str] = &["light", "dark"];

/// 無効/未指定の mode に対する既定値。
pub const FALLBACK_MODE: &str = "dark";

const BASE_TOKENS: &str = include_str!("../theme/base.tokens.json");
const PRODUCT_TOKENS: &str = include_str!("../theme/product.tokens.json");

/// crate 埋め込みの product token 文書を解釈順で返す。
///
/// # Errors
/// 埋め込み JSON が DTCG profile として不正なとき(実装ミスのみ;
/// 起動前の `resolve` で検出される)。
pub fn documents() -> Result<Vec<TokenDocument>, TokenError> {
    Ok(vec![
        TokenDocument::from_json(BASE_TOKENS)?,
        TokenDocument::from_json(PRODUCT_TOKENS)?,
    ])
}

/// `mode` (`MODES` のいずれか)で product theme を解決する。
///
/// # Errors
/// `mode` が `MODES` に無い場合、または token 解決(alias/layer/
/// mode)が失敗した場合。
pub fn resolve(mode: &str) -> Result<ResolvedTheme, ResolveError> {
    let docs = documents().map_err(ResolveError::Document)?;
    ThemeResolver::resolve(&docs, mode)
}

/// 起動時に window mount へ渡す theme 選択。
#[derive(Debug)]
pub enum ThemeSelection {
    /// 単一 theme。`None` は renderer の literal fallback。
    Fixed(Option<ResolvedTheme>),
    /// OS 外観へ追従させる light/dark ペア。
    Follow {
        /// light mode の resolved theme。
        light: ResolvedTheme,
        /// dark mode の resolved theme。
        dark: ResolvedTheme,
    },
}

impl Default for ThemeSelection {
    fn default() -> Self {
        Self::Fixed(None)
    }
}

/// mode 名を添えた resolver 失敗。起動 log の退避理由に使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeDiagnostic {
    /// 解決に失敗した mode。
    pub mode: &'static str,
    /// resolver が返した error の表示文字列。
    pub error: String,
}

impl std::fmt::Display for ThemeDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} theme resolve failed: {}", self.mode, self.error)
    }
}

/// `choose` が選んだ theme と失敗診断。
#[derive(Debug)]
pub struct ThemeChoice {
    /// 利用者が指定した mode 名。
    pub requested: &'static str,
    /// window mount へ渡す選択。
    pub selection: ThemeSelection,
    /// 固定へ退避する原因となった resolver 失敗。
    pub diagnostics: Vec<ThemeDiagnostic>,
}

/// preferences の mode から Fixed/Follow を選ぶ。
///
/// `Light`/`Dark` は指定側を 1 回だけ解決し、失敗時は literal fallback 用の
/// `Fixed(None)` へ退避する。`System` は light/dark を 1 回ずつ解決し、
/// 両方成功なら `Follow`、片方だけなら成功側の固定、両方失敗なら
/// `Fixed(None)` を返す。OS 設定は読まず、解決は注入された resolver だけが行う。
pub fn choose<F, E>(mode: ThemeMode, mut resolve: F) -> ThemeChoice
where
    F: FnMut(&'static str) -> Result<ResolvedTheme, E>,
    E: std::fmt::Display,
{
    match mode {
        ThemeMode::Light => choose_fixed("light", &mut resolve),
        ThemeMode::Dark => choose_fixed("dark", &mut resolve),
        ThemeMode::System => choose_system(&mut resolve),
    }
}

fn choose_fixed<F, E>(mode: &'static str, resolve: &mut F) -> ThemeChoice
where
    F: FnMut(&'static str) -> Result<ResolvedTheme, E>,
    E: std::fmt::Display,
{
    let (theme, diagnostics) = match resolve(mode) {
        Ok(theme) => (Some(theme), Vec::new()),
        Err(error) => (None, vec![diagnostic(mode, error)]),
    };
    ThemeChoice {
        requested: mode,
        selection: ThemeSelection::Fixed(theme),
        diagnostics,
    }
}

fn choose_system<F, E>(resolve: &mut F) -> ThemeChoice
where
    F: FnMut(&'static str) -> Result<ResolvedTheme, E>,
    E: std::fmt::Display,
{
    let light = resolve("light");
    let dark = resolve("dark");
    let mut diagnostics = Vec::new();
    let selection = match (light, dark) {
        (Ok(light), Ok(dark)) => ThemeSelection::Follow { light, dark },
        (Ok(light), Err(error)) => {
            diagnostics.push(diagnostic("dark", error));
            ThemeSelection::Fixed(Some(light))
        }
        (Err(error), Ok(dark)) => {
            diagnostics.push(diagnostic("light", error));
            ThemeSelection::Fixed(Some(dark))
        }
        (Err(light_error), Err(dark_error)) => {
            diagnostics.push(diagnostic("light", light_error));
            diagnostics.push(diagnostic("dark", dark_error));
            ThemeSelection::Fixed(None)
        }
    };
    ThemeChoice {
        requested: "system",
        selection,
        diagnostics,
    }
}

fn diagnostic<E: std::fmt::Display>(mode: &'static str, error: E) -> ThemeDiagnostic {
    ThemeDiagnostic {
        mode,
        error: error.to_string(),
    }
}
