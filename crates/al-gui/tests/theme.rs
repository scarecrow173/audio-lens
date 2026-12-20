//! AL-G2: product theme/preferences の検証。

use std::cell::RefCell;

use al_gui::preferences::{GuiPreferences, ThemeMode, WindowPrefs};
use al_gui::theme::{self, FALLBACK_MODE, MODES, ThemeSelection};
use ruviform_ui_theme::{ColorSpace, LengthUnit, ResolvedColor, ResolvedTheme, ResolvedValue};

fn srgb(hex: &str) -> ResolvedColor {
    let channel = |range: std::ops::Range<usize>| {
        f64::from(u8::from_str_radix(&hex[range], 16).unwrap()) / 255.0
    };
    ResolvedColor {
        space: ColorSpace::Srgb,
        components: [channel(1..3), channel(3..5), channel(5..7)],
        alpha: 1.0,
    }
}

fn relative_luminance(color: ResolvedColor) -> f64 {
    let linear = |s: f64| {
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let [red, green, blue] = color.components.map(linear);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn contrast_ratio(a: ResolvedColor, b: ResolvedColor) -> f64 {
    let (x, y) = (relative_luminance(a), relative_luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn resolves_light_and_dark() {
    for mode in MODES {
        let theme = theme::resolve(mode).unwrap_or_else(|e| panic!("resolve {mode}: {e}"));
        assert_eq!(theme.mode(), *mode);
        assert!(theme.color("color.bg").is_some(), "{mode} lacks color.bg");
        assert!(theme.color("color.fg").is_some(), "{mode} lacks color.fg");
        assert!(theme.color("color.accent").is_some(), "{mode} lacks accent");
    }
}

#[test]
fn modes_differ_in_surface_colors() {
    let light = theme::resolve("light").unwrap();
    let dark = theme::resolve("dark").unwrap();
    assert_ne!(
        light.color("color.bg"),
        dark.color("color.bg"),
        "light/dark bg must differ"
    );
    assert_ne!(
        light.color("color.fg"),
        dark.color("color.fg"),
        "light/dark fg must differ"
    );
}

#[test]
fn product_layer_aliases_resolve_to_palette() {
    let theme = theme::resolve("dark").unwrap();
    // product `color.accent` は `{color.brand}` alias 経由で
    // primitive palette 値へ解決される。
    let accent = theme.color("color.accent").expect("accent");
    let brand = theme.color("color.brand").expect("primitive brand");
    assert_eq!(accent, brand);
    // waveform 製品 token も palette へ解決される。
    assert_eq!(theme.color("color.waveform"), Some(brand));
}

#[test]
fn invalid_mode_is_rejected() {
    assert!(theme::resolve("auto").is_err());
}

#[test]
fn preferences_serde_round_trip() {
    let prefs = GuiPreferences {
        theme_mode: ThemeMode::Dark,
        window: WindowPrefs {
            width: 1600,
            height: 900,
            resizable: false,
        },
        base_dir: Some("C:/work/jobs".into()),
    };
    let text = serde_json::to_string(&prefs).unwrap();
    let back: GuiPreferences = serde_json::from_str(&text).unwrap();
    assert_eq!(prefs, back);
}

#[test]
fn preferences_load_or_default_on_corruption() {
    let dir = al_testkit::temp::test_tmp_root()
        .join(format!("al-gui-prefs-test-{}-corrupt", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gui-preferences.json");
    std::fs::write(&path, "{ not json").unwrap();
    let prefs = GuiPreferences::load_or_default(&path);
    assert_eq!(prefs, GuiPreferences::default());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preferences_save_then_load() {
    let dir =
        al_testkit::temp::test_tmp_root().join(format!("al-gui-prefs-test-{}", std::process::id()));
    let path = dir.join("nested").join("gui-preferences.json");
    let prefs = GuiPreferences {
        theme_mode: ThemeMode::Light,
        ..GuiPreferences::default()
    };
    prefs.save(&path).unwrap();
    let back = GuiPreferences::load(&path).unwrap();
    assert_eq!(prefs, back);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolved_mode_matrix() {
    let system = GuiPreferences {
        theme_mode: ThemeMode::System,
        ..GuiPreferences::default()
    };
    assert_eq!(system.resolved_mode(Some("light")), "light");
    assert_eq!(system.resolved_mode(Some("dark")), "dark");
    assert_eq!(system.resolved_mode(Some("bogus")), FALLBACK_MODE);
    assert_eq!(system.resolved_mode(None), FALLBACK_MODE);
    let light = GuiPreferences {
        theme_mode: ThemeMode::Light,
        ..GuiPreferences::default()
    };
    assert_eq!(light.resolved_mode(None), "light");
    assert_eq!(light.resolved_mode(Some("dark")), "light");
}

fn injected_resolver<'a>(
    calls: &'a RefCell<Vec<&'static str>>,
    light: Result<ResolvedTheme, &'static str>,
    dark: Result<ResolvedTheme, &'static str>,
) -> impl FnMut(&'static str) -> Result<ResolvedTheme, &'static str> + 'a {
    move |mode| {
        calls.borrow_mut().push(mode);
        match mode {
            "light" => light.clone(),
            "dark" => dark.clone(),
            other => panic!("unexpected resolver mode {other}"),
        }
    }
}

#[test]
fn choose_fixed_resolves_only_the_requested_mode_once() {
    for (theme_mode, requested) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let calls = RefCell::new(Vec::new());
        let choice = theme::choose(
            theme_mode,
            injected_resolver(
                &calls,
                theme::resolve("light").map_err(|_| "light failed"),
                theme::resolve("dark").map_err(|_| "dark failed"),
            ),
        );
        assert_eq!(choice.requested, requested);
        assert_eq!(calls.borrow().as_slice(), [requested]);
        assert!(choice.diagnostics.is_empty());
        match choice.selection {
            ThemeSelection::Fixed(Some(theme)) => assert_eq!(theme.mode(), requested),
            other => panic!("fixed success expected, got {other:?}"),
        }
    }
}

#[test]
fn choose_fixed_failure_resolves_once_and_uses_the_literal_fallback() {
    for (theme_mode, requested) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let calls = RefCell::new(Vec::new());
        let choice = theme::choose(
            theme_mode,
            injected_resolver(&calls, Err("light failed"), Err("dark failed")),
        );
        assert_eq!(calls.borrow().as_slice(), [requested]);
        assert_eq!(choice.diagnostics.len(), 1);
        assert_eq!(choice.diagnostics[0].mode, requested);
        assert!(
            matches!(choice.selection, ThemeSelection::Fixed(None)),
            "fixed failure must keep the literal fallback"
        );
    }
}

#[test]
fn choose_system_resolves_light_and_dark_once_for_every_success_count() {
    for (light, dark) in [
        (
            theme::resolve("light").map_err(|_| "light failed"),
            theme::resolve("dark").map_err(|_| "dark failed"),
        ),
        (
            theme::resolve("light").map_err(|_| "light failed"),
            Err("dark failed"),
        ),
        (
            Err("light failed"),
            theme::resolve("dark").map_err(|_| "dark failed"),
        ),
        (Err("light failed"), Err("dark failed")),
    ] {
        let successes = usize::from(light.is_ok()) + usize::from(dark.is_ok());
        let calls = RefCell::new(Vec::new());
        let choice = theme::choose(ThemeMode::System, injected_resolver(&calls, light, dark));
        assert_eq!(choice.requested, "system");
        assert_eq!(calls.borrow().as_slice(), ["light", "dark"]);
        match (successes, choice.selection) {
            (2, ThemeSelection::Follow { light, dark }) => {
                assert_eq!(light.mode(), "light");
                assert_eq!(dark.mode(), "dark");
                assert!(choice.diagnostics.is_empty());
            }
            (1, ThemeSelection::Fixed(Some(theme))) => {
                assert_eq!(choice.diagnostics.len(), 1);
                assert_ne!(theme.mode(), choice.diagnostics[0].mode);
            }
            (0, ThemeSelection::Fixed(None)) => {
                assert_eq!(
                    choice
                        .diagnostics
                        .iter()
                        .map(|diagnostic| diagnostic.mode)
                        .collect::<Vec<_>>(),
                    ["light", "dark"]
                );
            }
            (successes, other) => panic!("unexpected system outcome {successes}: {other:?}"),
        }
    }
}

#[test]
fn window_spec_maps_prefs() {
    let prefs = GuiPreferences {
        window: WindowPrefs {
            width: 1024,
            height: 640,
            resizable: false,
        },
        ..GuiPreferences::default()
    };
    let spec = prefs.window_spec("AudioLens");
    assert_eq!(spec.title, "AudioLens");
    assert_eq!(spec.logical_size.width, 1024);
    assert_eq!(spec.logical_size.height, 640);
    assert!(!spec.resizable);
}

#[test]
fn resolved_theme_values_are_typed() {
    let theme = theme::resolve("dark").unwrap();
    // product 層の値は ResolvedValue::Color として取れる。
    match theme.get("color.accent") {
        Some(ResolvedValue::Color(_)) => {}
        other => panic!("color.accent should be a color, got {other:?}"),
    }
}

#[test]
fn desktop_palette_binds_all_renderer_roles_in_both_modes() {
    for mode in MODES {
        let actual = theme::resolve(mode).unwrap();
        let expected: [(&str, &str, &str); 15] = match *mode {
            "light" => [
                ("surface.bg", "color.bg", "#f8fafc"),
                ("surface.raised", "color.surface", "#e2e8f0"),
                ("surface.border", "color.neutral.300", "#94a3b8"),
                ("text.primary", "color.fg", "#0f172a"),
                ("text.dim", "color.muted", "#475569"),
                ("accent.primary", "color.accent", "#0ea5e9"),
                ("state.error", "color.bad", "#dc2626"),
                ("state.disabled", "color.neutral.300", "#94a3b8"),
                ("control.track", "color.neutral.300", "#94a3b8"),
                ("control.fill", "color.accent", "#0ea5e9"),
                ("control.thumb", "color.fg", "#0f172a"),
                ("viz.waveform", "color.waveform", "#0ea5e9"),
                ("viz.waveform_rms", "color.neutral.600", "#475569"),
                ("viz.baseline", "color.neutral.300", "#94a3b8"),
                ("viz.cursor", "color.fg", "#0f172a"),
            ],
            "dark" => [
                ("surface.bg", "color.bg", "#0f172a"),
                ("surface.raised", "color.surface", "#1e293b"),
                ("surface.border", "color.neutral.600", "#475569"),
                ("text.primary", "color.fg", "#f8fafc"),
                ("text.dim", "color.neutral.300", "#94a3b8"),
                ("accent.primary", "color.accent", "#38bdf8"),
                ("state.error", "color.bad", "#f87171"),
                ("state.disabled", "color.neutral.600", "#475569"),
                ("control.track", "color.neutral.600", "#475569"),
                ("control.fill", "color.accent", "#38bdf8"),
                ("control.thumb", "color.fg", "#f8fafc"),
                ("viz.waveform", "color.waveform", "#38bdf8"),
                ("viz.waveform_rms", "color.neutral.300", "#94a3b8"),
                ("viz.baseline", "color.neutral.600", "#475569"),
                ("viz.cursor", "color.fg", "#f8fafc"),
            ],
            other => panic!("unexpected mode {other}"),
        };
        for (role, source, hex) in expected {
            let expected_color = srgb(hex);
            let source_color = actual
                .color(source)
                .unwrap_or_else(|| panic!("{mode} lacks source {source}"));
            assert_eq!(
                source_color, expected_color,
                "{mode}: source {source} for {role}"
            );
            assert_eq!(
                actual.color(role),
                Some(source_color),
                "{mode}: renderer role {role} follows {source}"
            );
            assert_eq!(
                actual.color(role),
                Some(expected_color),
                "{mode}: renderer role {role}"
            );
        }
    }
}

#[test]
fn renderer_spacing_is_fixed_in_type_unit_and_value() {
    for mode in MODES {
        let actual = theme::resolve(mode).unwrap();
        for (key, value) in [("space.sm", 8.0), ("space.md", 12.0)] {
            match actual.get(key) {
                Some(ResolvedValue::Length(length)) => {
                    assert_eq!(length.unit, LengthUnit::Px, "{mode}: {key} unit");
                    assert_eq!(length.value, value, "{mode}: {key} value");
                }
                other => panic!("{mode}: {key} should be a dimension, got {other:?}"),
            }
        }
    }
}

#[test]
fn semantic_color_contrast_matches_design_calculation() {
    for (mode, dim_raised, waveform_bg) in [
        ("light", 6.146_802_322_753_884, 2.648_835_247_832_107_3),
        ("dark", 5.705_336_167_182_281, 8.333_436_820_893_093),
    ] {
        let actual = theme::resolve(mode).unwrap();
        let dim = actual.color("text.dim").expect("text.dim");
        let raised = actual.color("surface.raised").expect("surface.raised");
        let waveform = actual.color("viz.waveform").expect("viz.waveform");
        let bg = actual.color("surface.bg").expect("surface.bg");
        assert!(
            (contrast_ratio(dim, raised) - dim_raised).abs() < 0.000_001,
            "{mode}: text.dim against surface.raised"
        );
        assert!(
            (contrast_ratio(waveform, bg) - waveform_bg).abs() < 0.000_001,
            "{mode}: viz.waveform against surface.bg"
        );
    }
}
