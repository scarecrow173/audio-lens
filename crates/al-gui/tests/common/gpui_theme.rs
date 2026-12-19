//! gpui-test 限定の製品 theme fixture。mount 入力は製品の
//! `GuiPreferences → theme::resolve → DesktopSession` 経路だけを通す。

use al_gui::desktop::DesktopSession;
use al_gui::preferences::{GuiPreferences, ThemeMode};
use al_gui::theme;
use ruviform_ui::view::ViewHost;
use ruviform_ui::{DataRegistry, UiRuntime};
use ruviform_ui_gpui::ViewMount;
use ruviform_ui_theme::{LengthUnit, ResolvedColor, ResolvedTheme};

/// gpui-test の mount theme 条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeFixture {
    /// 製品 light theme。
    Light,
    /// 製品 dark theme。
    Dark,
    /// renderer literal fallback の対照群。
    ExplicitFallback,
}

impl ThemeFixture {
    /// 製品 mode 名。fallback は製品 mode を持たない。
    #[must_use]
    pub fn mode(self) -> Option<&'static str> {
        match self {
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
            Self::ExplicitFallback => None,
        }
    }

    fn preference_mode(self) -> Option<ThemeMode> {
        match self {
            Self::Light => Some(ThemeMode::Light),
            Self::Dark => Some(ThemeMode::Dark),
            Self::ExplicitFallback => None,
        }
    }
}

/// 製品 theme mount の検査済み証拠。
#[derive(Debug, Clone, PartialEq)]
pub struct ProductThemeEvidence {
    /// 解決済み mode。
    pub mode: &'static str,
    /// `surface.bg`。
    pub surface_bg: ResolvedColor,
    /// `text.primary`。
    pub text_primary: ResolvedColor,
    /// `viz.waveform`。
    pub viz_waveform: ResolvedColor,
    /// `space.sm` の px 値。
    pub space_sm: f64,
    /// `space.md` の px 値。
    pub space_md: f64,
}

/// mount へ注入した theme の検査結果。
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeMountEvidence {
    /// 製品 theme。
    Product(ProductThemeEvidence),
    /// 明示的な literal fallback 対照群。
    ExplicitFallback,
}

impl ThemeMountEvidence {
    /// 製品 theme 証拠を取り出す。fallback では panic にする。
    #[must_use]
    pub fn product(&self) -> &ProductThemeEvidence {
        match self {
            Self::Product(evidence) => evidence,
            Self::ExplicitFallback => panic!("explicit fallback has no product theme evidence"),
        }
    }
}

/// fixture 条件の `ViewMount` を作る。`theme::resolve` の失敗を
/// `None` へ潰さず、製品 session の固定 theme 経路で注入する。
#[must_use]
pub fn themed_view_mount(host: ViewHost, fixture: ThemeFixture) -> ViewMount {
    let theme = match fixture {
        ThemeFixture::ExplicitFallback => None,
        ThemeFixture::Light | ThemeFixture::Dark => {
            let prefs = GuiPreferences {
                theme_mode: fixture.preference_mode().expect("product fixture mode"),
                ..GuiPreferences::default()
            };
            let name = prefs.resolved_mode(None);
            assert_eq!(
                Some(name),
                fixture.mode(),
                "preferences must resolve the fixture mode"
            );
            let resolved = theme::resolve(name).expect("product theme must resolve");
            let mut session = DesktopSession::new(UiRuntime::new(DataRegistry::new()));
            session.set_theme(resolved);
            Some(
                session
                    .theme()
                    .expect("fixed product theme must be retained")
                    .clone(),
            )
        }
    };
    ViewMount { host, theme }
}

fn color(theme: &ResolvedTheme, key: &str) -> Result<ResolvedColor, String> {
    theme
        .color(key)
        .ok_or_else(|| format!("{} must resolve to a color", key))
}

fn space_px(theme: &ResolvedTheme, key: &str, expected: f64) -> Result<f64, String> {
    let length = theme
        .length(key)
        .ok_or_else(|| format!("{key} must resolve to a dimension"))?;
    if length.unit != LengthUnit::Px {
        return Err(format!("{key} unit must be px, got {:?}", length.unit));
    }
    if length.value != expected {
        return Err(format!(
            "{key} must be {expected}px, got {}px",
            length.value
        ));
    }
    Ok(length.value)
}

/// mount 直前の theme input を fixture 条件と製品 token alias で検査する。
/// 未定義同士の `None == None` は成功にしない。
pub fn validate_view_mount_theme(
    mount: &ViewMount,
    fixture: ThemeFixture,
) -> Result<ThemeMountEvidence, String> {
    match fixture {
        ThemeFixture::ExplicitFallback => {
            if mount.theme.is_some() {
                Err("explicit fallback mount must not carry a product theme".to_string())
            } else {
                Ok(ThemeMountEvidence::ExplicitFallback)
            }
        }
        ThemeFixture::Light | ThemeFixture::Dark => {
            let expected_mode = fixture.mode().expect("product fixture mode");
            let theme = mount
                .theme
                .as_ref()
                .ok_or_else(|| format!("{expected_mode} mount is missing its product theme"))?;
            if theme.mode() != expected_mode {
                return Err(format!(
                    "mount theme mode must be {expected_mode}, got {}",
                    theme.mode()
                ));
            }
            let surface_bg = color(theme, "surface.bg")?;
            let text_primary = color(theme, "text.primary")?;
            let viz_waveform = color(theme, "viz.waveform")?;
            for (role, source, actual) in [
                ("surface.bg", "color.bg", surface_bg),
                ("text.primary", "color.fg", text_primary),
                ("viz.waveform", "color.waveform", viz_waveform),
            ] {
                let alias = color(theme, source)?;
                if actual != alias {
                    return Err(format!(
                        "{expected_mode}: {role} must follow product alias {source}"
                    ));
                }
            }
            Ok(ThemeMountEvidence::Product(ProductThemeEvidence {
                mode: expected_mode,
                surface_bg,
                text_primary,
                viz_waveform,
                space_sm: space_px(theme, "space.sm", 8.0)?,
                space_md: space_px(theme, "space.md", 12.0)?,
            }))
        }
    }
}

/// light/dark ペアが別 mode で、surface/text/viz color が実際に
/// 分かれることを検査する。
pub fn validate_light_dark_pair(
    light: &ProductThemeEvidence,
    dark: &ProductThemeEvidence,
) -> Result<(), String> {
    if light.mode != "light" || dark.mode != "dark" {
        return Err(format!(
            "expected light/dark evidence, got {}/{}",
            light.mode, dark.mode
        ));
    }
    for (key, light_color, dark_color) in [
        ("surface.bg", light.surface_bg, dark.surface_bg),
        ("text.primary", light.text_primary, dark.text_primary),
        ("viz.waveform", light.viz_waveform, dark.viz_waveform),
    ] {
        if light_color == dark_color {
            return Err(format!("light/dark {key} must differ"));
        }
    }
    Ok(())
}
