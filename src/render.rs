//! Filling templates and writing the results.

use crate::color::Rgb;
use crate::config::{resolve, Config, Target};
use crate::palette::Palette;
use crate::picture;
use anyhow::{anyhow, Context, Result};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, UndefinedBehavior, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const BUILTIN: &[(&str, &str)] = &[
    ("shinkiro", include_str!("../templates/shinkiro.json")),
    ("hyprland", include_str!("../templates/hyprland.lua")),
    ("hyprlock", include_str!("../templates/hyprlock.conf")),
    ("kitty", include_str!("../templates/kitty.conf")),
    ("zed", include_str!("../templates/zed.json")),
    ("neovim", include_str!("../templates/neovim.lua")),
    ("lualine", include_str!("../templates/lualine.lua")),
    (
        "telegram",
        include_str!("../templates/telegram.tdesktop-theme"),
    ),
    ("firefox", include_str!("../templates/firefox.json")),
    ("openrgb", include_str!("../templates/openrgb.sh")),
    ("newt", include_str!("../templates/newt")),
];

/// Pictures for the chats of Telegram.
pub const BACKGROUNDS: &[(&str, &str)] = &[
    ("night", include_str!("../templates/chat/night.svg")),
    ("pond", include_str!("../templates/chat/pond.svg")),
    ("mist", include_str!("../templates/chat/mist.svg")),
];

fn color(v: &str) -> Result<Rgb, Error> {
    Rgb::parse(v).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("{v:?} is not a colour like #7650e2"),
        )
    })
}

fn environment() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|_| AutoEscape::None);
    env.set_keep_trailing_newline(true);
    env.set_trim_blocks(true);
    env.set_lstrip_blocks(true);
    env.add_filter("strip", |v: String| v.trim_start_matches('#').to_string());
    env.add_filter("alpha", |v: String, a: f64| -> Result<String, Error> {
        Ok(format!(
            "{}{:02x}",
            color(&v)?,
            (a.clamp(0.0, 1.0) * 255.0).round() as u8
        ))
    });
    env.add_filter(
        "mix",
        |v: String, other: String, t: f64| -> Result<String, Error> {
            Ok(color(&v)?
                .mix(color(&other)?, t.clamp(0.0, 1.0))
                .to_string())
        },
    );
    env.add_filter("rgb", |v: String| -> Result<String, Error> {
        let c = color(&v)?;
        Ok(format!("{}, {}, {}", c.0, c.1, c.2))
    });
    env.add_filter("sh", |v: String| format!("'{}'", v.replace('\'', r"'\''")));
    env
}

/// Material You names, so that templates written for matugen keep working.
fn material(p: &Palette) -> Vec<(&'static str, Rgb)> {
    let black = Rgb(0, 0, 0);
    let (bright, soft, on_soft) = (p.accent_bright, p.accent_soft, p.on_accent_soft);
    let (sign, sign_bright, sign_deep) = (
        crate::palette::SUMIRE,
        crate::palette::SUMIRE_BRIGHT,
        crate::palette::SUMIRE_DEEP,
    );
    let error_box = p.error.mix(p.void, 0.62);
    vec![
        ("background", p.surface),
        ("on_background", p.text),
        ("surface", p.surface),
        ("surface_dim", p.surface),
        ("surface_bright", p.line),
        ("surface_tint", bright),
        ("surface_container_lowest", p.void),
        ("surface_container_low", p.surface.mix(p.container, 0.5)),
        ("surface_container", p.container),
        ("surface_container_high", p.container_high),
        ("surface_container_highest", p.container_highest),
        ("surface_variant", p.line),
        ("on_surface", p.text),
        ("on_surface_variant", p.text_muted),
        ("inverse_surface", p.text),
        ("inverse_on_surface", p.surface),
        ("inverse_primary", p.accent),
        ("outline", p.outline),
        ("outline_variant", p.line),
        ("shadow", black),
        ("scrim", black),
        ("source_color", p.accent),
        ("primary", bright),
        ("on_primary", p.surface),
        ("primary_container", soft),
        ("on_primary_container", on_soft),
        ("primary_fixed", on_soft),
        ("primary_fixed_dim", bright),
        ("on_primary_fixed", p.surface),
        ("on_primary_fixed_variant", soft),
        ("secondary", p.text_muted),
        ("on_secondary", p.surface),
        ("secondary_container", soft),
        ("on_secondary_container", on_soft),
        ("secondary_fixed", p.text),
        ("secondary_fixed_dim", p.text_muted),
        ("on_secondary_fixed", p.surface),
        ("on_secondary_fixed_variant", soft),
        ("tertiary", sign_bright),
        ("on_tertiary", p.surface),
        ("tertiary_container", sign_deep),
        ("on_tertiary_container", p.text),
        ("tertiary_fixed", sign_bright),
        ("tertiary_fixed_dim", sign),
        ("on_tertiary_fixed", p.surface),
        ("on_tertiary_fixed_variant", sign_deep),
        ("error", p.error),
        ("on_error", p.void),
        ("error_container", error_box),
        ("on_error_container", p.text),
    ]
}

/// Everything a template can use.
pub fn context(p: &Palette, wallpaper: &str) -> Value {
    let hexes = |list: Vec<(&'static str, Rgb)>| -> Vec<(String, Value)> {
        list.into_iter()
            .map(|(k, c)| (k.to_string(), Value::from(c.to_string())))
            .collect()
    };
    let named = hexes(p.named());
    let extra = hexes(material(p));
    let term: Vec<_> = (0..16)
        .map(|i| (format!("color{i}"), Value::from(p.term[i].to_string())))
        .collect();
    let mut all = named.clone();
    all.push(("palette".into(), Value::from_iter(named)));
    all.push(("md3".into(), Value::from_iter(extra)));
    all.push(("term".into(), Value::from_iter(term)));
    all.push(("glass".into(), Value::from(p.glass)));
    all.push(("glass_window".into(), Value::from(p.glass_window)));
    all.push(("light".into(), Value::from(p.light)));
    all.push(("wallpaper".into(), Value::from(wallpaper)));
    Value::from_iter(all)
}

/// Reads a template: `builtin:<name>` from the given list or a file.
fn read(template: &str, builtin: &[(&str, &str)], base: &Path) -> Result<String> {
    if let Some(name) = template.strip_prefix("builtin:") {
        return builtin
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, text)| text.to_string())
            .ok_or_else(|| anyhow!("there is no built-in template {name:?}"));
    }
    let path = resolve(template, base);
    fs::read_to_string(&path).with_context(|| format!("cannot read template {}", path.display()))
}

pub fn source(target: &Target) -> Result<String> {
    read(&target.template, BUILTIN, &target.base)
}

/// Fills the templates of a target and writes the result. Returns false when nothing changed.
pub fn paint(target: &Target, context: &Value, output: &Path, dry_run: bool) -> Result<bool> {
    let text = fill(&target.name, &source(target)?, context, &target.vars)?;
    let Some(background) = &target.background else {
        return if dry_run {
            Ok(fs::read(output).map_or(true, |old| old != text.as_bytes()))
        } else {
            write(output, text)
        };
    };
    let svg = read(background, BACKGROUNDS, &target.base)?;
    let svg = fill(background, &svg, context, &target.vars)?;
    if picture::is_current(output, &text, &svg) {
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    write(output, picture::theme(&text, &svg)?)
}

pub fn fill(name: &str, text: &str, context: &Value, vars: &toml::Table) -> Result<String> {
    let mut env = environment();
    env.add_template_owned(name.to_string(), text.to_string())?;
    let vars = Value::from_serialize(vars);
    let context = minijinja::context! { vars, ..context.clone() };
    Ok(env.get_template(name)?.render(context)?)
}

/// Replaces the file in one step, so that no program ever reads half of it.
/// A symlink (dotfiles kept with stow) stays a symlink. Returns false when nothing changed.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<bool> {
    let content = content.as_ref();
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(false);
    }
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = real
        .parent()
        .ok_or_else(|| anyhow!("{} has no parent folder", real.display()))?;
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let name = real.file_name().unwrap_or_default().to_string_lossy();
    let temp: PathBuf = dir.join(format!(".{name}.shakkei-{}", std::process::id()));
    let result = fs::write(&temp, content)
        .and_then(|_| match fs::metadata(&real) {
            Ok(meta) => fs::set_permissions(&temp, meta.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|_| fs::rename(&temp, &real));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.with_context(|| format!("cannot write {}", real.display()))?;
    Ok(true)
}

pub fn targets(config: &Config) -> impl Iterator<Item = &Target> {
    config.targets.iter().filter(|t| t.enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast;
    use crate::palette::Rules;
    use crate::view::View;

    fn filled(name: &str) -> String {
        let palette = Palette::new(&View::from_color(Rgb(0x0a, 0x71, 0xf2)), Rules::default());
        let config = Config::parse(&crate::config::starter(), Path::new("/")).unwrap();
        let target = config
            .targets
            .iter()
            .find(|t| t.template == format!("builtin:{name}"))
            .unwrap();
        fill(
            name,
            &source(target).unwrap(),
            &context(&palette, "/tmp/it's a \"wall\".png"),
            &target.vars,
        )
        .unwrap()
    }

    #[test]
    fn every_builtin_fills_and_is_in_the_starter_config() {
        for (name, _) in BUILTIN {
            let text = filled(name);
            assert!(!text.contains("{{") && !text.contains("{%"), "{name}");
        }
    }

    #[test]
    fn json_templates_are_json() {
        for name in ["shinkiro", "zed", "firefox"] {
            serde_json::from_str::<serde_json::Value>(&filled(name))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn every_background_can_be_drawn() {
        let palette = Palette::new(&View::default(), Rules::default());
        for (name, text) in BACKGROUNDS {
            let vars = toml::Table::new();
            let svg = fill(name, text, &context(&palette, ""), &vars).unwrap();
            assert!(!svg.contains("{{"), "{name}");
            picture::theme("", &svg).unwrap_or_else(|e| panic!("{name}: {e:#}"));
        }
    }

    /// Zed paints `background` only under the middle of the window. The two bars lie outside.
    #[test]
    fn zed_bars_are_as_dense_as_the_window() {
        let theme: serde_json::Value = serde_json::from_str(&filled("zed")).unwrap();
        let style = &theme["themes"][0]["style"];
        for bar in [
            "title_bar.background",
            "title_bar.inactive_background",
            "status_bar.background",
        ] {
            assert_eq!(style[bar], style["background"], "{bar}");
        }
    }

    #[test]
    fn telegram_pairs_are_readable() {
        let text = filled("telegram");
        let get = |key: &str| {
            let line = text
                .lines()
                .find(|l| l.starts_with(&format!("{key}: ")))
                .unwrap_or_else(|| panic!("{key}"));
            Rgb::parse(&line[key.len() + 2..key.len() + 9]).unwrap()
        };
        for (fg, bg, least) in [
            ("windowFg", "windowBg", 7.0),
            ("windowSubTextFg", "windowBg", 4.5),
            ("windowActiveTextFg", "windowBg", 4.5),
            ("windowFgActive", "windowBgActive", 4.5),
            ("activeButtonFg", "activeButtonBg", 4.5),
            ("menuIconFg", "menuBg", 4.5),
            ("dialogsNameFg", "windowBg", 7.0),
            ("dialogsTextFg", "windowBg", 4.5),
            ("dialogsDateFg", "windowBg", 4.5),
            ("dialogsNameFgActive", "dialogsBgActive", 7.0),
            ("dialogsTextFgActive", "dialogsBgActive", 4.5),
            ("dialogsUnreadFg", "dialogsUnreadBg", 4.5),
            ("historyTextInFg", "msgInBg", 7.0),
            ("historyTextOutFg", "msgOutBg", 7.0),
            ("historyLinkInFg", "msgInBg", 4.5),
            ("historyLinkOutFg", "msgOutBg", 4.5),
            ("msgInDateFg", "msgInBg", 4.5),
            ("msgOutDateFg", "msgOutBg", 4.5),
            ("msgInMonoFg", "msgInBg", 4.5),
            ("msgOutMonoFg", "msgOutBg", 4.5),
            ("sideBarTextFg", "sideBarBg", 4.5),
            ("sideBarTextFgActive", "sideBarBgActive", 4.5),
            ("tooltipFg", "tooltipBg", 7.0),
            ("attentionButtonFg", "windowBg", 4.5),
            ("placeholderFg", "windowBg", 4.5),
        ] {
            let got = contrast(get(fg), get(bg));
            assert!(got >= least, "{fg} on {bg}: {got:.2}");
        }
    }

    #[test]
    fn firefox_pairs_are_readable() {
        let theme: serde_json::Value = serde_json::from_str(&filled("firefox")).unwrap();
        let get = |key: &str| Rgb::parse(theme["colors"][key].as_str().unwrap()).unwrap();
        for (fg, bg, least) in [
            ("tab_text", "tab_selected", 7.0),
            ("tab_background_text", "frame", 4.5),
            ("toolbar_text", "toolbar", 7.0),
            ("icons", "toolbar", 4.5),
            ("icons_attention", "toolbar", 3.0),
            ("icons", "button_background_active", 4.5),
            ("toolbar_field_text", "toolbar_field", 7.0),
            ("toolbar_field_text_focus", "toolbar_field_focus", 7.0),
            ("toolbar_field_border_focus", "toolbar", 3.0),
            (
                "toolbar_field_highlight_text",
                "toolbar_field_highlight",
                4.5,
            ),
            ("popup_text", "popup", 7.0),
            ("popup_highlight_text", "popup_highlight", 7.0),
            ("sidebar_text", "sidebar", 7.0),
            ("sidebar_highlight_text", "sidebar_highlight", 7.0),
            ("ntp_text", "ntp_background", 7.0),
            ("ntp_text", "ntp_card_background", 7.0),
        ] {
            let got = contrast(get(fg), get(bg));
            assert!(got >= least, "{fg} on {bg}: {got:.2}");
        }
    }

    #[test]
    fn openrgb_starts_once_or_not_at_all() {
        let calls = |vars: &str| {
            let palette = Palette::new(&View::default(), Rules::default());
            let text = include_str!("../templates/openrgb.sh");
            let vars = toml::from_str(vars).unwrap();
            let text = fill("openrgb", text, &context(&palette, ""), &vars).unwrap();
            let lines = text.lines().filter(|l| l.starts_with("openrgb"));
            lines.map(str::to_owned).collect::<Vec<_>>()
        };
        assert!(
            calls("devices = []").is_empty(),
            "alone it would open a window"
        );
        let two = calls("devices = [{ name = \"A B\" }, { name = \"C\", mode = \"static\" }]");
        assert_eq!(two.len(), 1);
        assert!(two[0].contains("-d 'A B' -m 'direct' -c "));
        assert!(two[0].contains(" -d 'C' -m 'static' -c "));
    }

    #[test]
    fn all_material_names_work() {
        let palette = Palette::new(&View::default(), Rules::default());
        let context = context(&palette, "");
        for (name, color) in material(&palette) {
            let text = format!("{{{{ md3.{name} }}}}");
            assert_eq!(
                fill("x", &text, &context, &toml::Table::new()).unwrap(),
                color.to_string()
            );
        }
    }

    #[test]
    fn wrong_names_are_errors() {
        let palette = Palette::new(&View::default(), Rules::default());
        assert!(fill(
            "x",
            "{{ acent }}",
            &context(&palette, ""),
            &toml::Table::new()
        )
        .is_err());
    }

    #[test]
    fn writing_keeps_symlinks() {
        let dir = std::env::temp_dir().join(format!("shakkei-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let (real, link) = (dir.join("dotfiles/a.conf"), dir.join("a.conf"));
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(write(&link, "new").unwrap());
        assert!(!write(&link, "new").unwrap());
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
        fs::remove_dir_all(dir).unwrap();
    }
}
