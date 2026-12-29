//! `~/.config/shakkei/config.toml` and the paths around it.

use crate::palette::{LightChoice, Rules, Spectrum, Terminal};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};

fn default_borrow() -> f64 {
    Rules::default().borrow
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    light: LightChoice,
    #[serde(default)]
    spectrum: Spectrum,
    #[serde(default)]
    terminal: Terminal,
    #[serde(default = "default_borrow")]
    borrow: f64,
    #[serde(default, rename = "target")]
    pub targets: Vec<Target>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// In `apps/<name>/app.toml` the folder gives the name.
    #[serde(default)]
    pub name: String,
    /// `builtin:<name>` or a path, absolute or relative to the file that names it.
    pub template: String,
    pub output: String,
    /// Telegram only: an SVG template for the picture behind the chats,
    /// `builtin:<name>` or a path. The theme and the picture become one file.
    pub background: Option<String>,
    /// Shell command run after the file has changed.
    pub reload: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Free values for the template, seen there as `vars`.
    #[serde(default)]
    pub vars: toml::Table,
    /// The folder relative paths start from.
    #[serde(skip)]
    pub base: PathBuf,
}

impl Config {
    /// Reads the config and every app folder beside it.
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).with_context(|| {
            format!(
                "no config at {}; run `shakkei init` to create one",
                path.display()
            )
        })?;
        let base = path.parent().unwrap_or(Path::new("."));
        let mut config =
            Config::parse(&text, base).with_context(|| format!("in {}", path.display()))?;
        config.targets.extend(apps(&base.join("apps"))?);
        config.check()?;
        Ok(config)
    }

    pub fn parse(text: &str, base: &Path) -> Result<Config> {
        let mut config: Config = toml::from_str(text)?;
        for target in &mut config.targets {
            target.base = base.to_path_buf();
        }
        config.check()?;
        Ok(config)
    }

    fn check(&self) -> Result<()> {
        if !(0.0..=1.0).contains(&self.borrow) {
            bail!("borrow must be between 0 and 1, got {}", self.borrow);
        }
        let (mut names, mut outputs) = (HashSet::new(), HashSet::new());
        for t in &self.targets {
            if t.name.is_empty() {
                bail!("a target that writes {} has no name", t.output);
            }
            if !names.insert(&t.name) {
                bail!("two targets are called {}", t.name);
            }
            if t.enabled && !outputs.insert(&t.output) {
                bail!("two targets write to {}", t.output);
            }
        }
        Ok(())
    }

    pub fn rules(&self) -> Rules {
        Rules {
            light: self.light,
            spectrum: self.spectrum,
            terminal: self.terminal,
            borrow: self.borrow,
        }
    }
}

/// Every folder in `apps` is one program: `app.toml` and the template it names.
/// Such a folder can be shared as it is.
fn apps(dir: &Path) -> Result<Vec<Target>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut folders: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("app.toml").is_file())
        .collect();
    folders.sort();
    let read = |folder: PathBuf| {
        let file = folder.join("app.toml");
        let parse = || -> Result<Target> { Ok(toml::from_str(&std::fs::read_to_string(&file)?)?) };
        let mut target = parse().with_context(|| format!("in {}", file.display()))?;
        if target.name.is_empty() {
            target.name = folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        target.base = folder;
        Ok(target)
    };
    folders.into_iter().map(read).collect()
}

pub fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    match env::var_os(var).map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => home().join(fallback),
    }
}

pub fn config_path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("shakkei/config.toml")
}

/// Remembers the last wallpaper for `shakkei refresh`.
pub fn state_path() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("shakkei/last")
}

/// Expands `~` and makes relative paths start at `base`.
pub fn resolve(path: &str, base: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => base.join(path),
    }
}

pub fn in_path(program: &str) -> bool {
    env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|dir| dir.join(program).is_file()))
}

/// The first config, with the programs found on this machine switched on.
pub fn starter() -> String {
    let on = |programs: &[&str]| programs.iter().any(|p| in_path(p)).to_string();
    include_str!("../templates/config.toml")
        .replace("@hyprland@", &on(&["Hyprland", "hyprctl"]))
        .replace("@hyprlock@", &on(&["hyprlock"]))
        .replace("@kitty@", &on(&["kitty"]))
        .replace("@zed@", &on(&["zed", "zeditor", "zedit"]))
        .replace("@neovim@", &on(&["nvim"]))
        .replace(
            "@telegram@",
            &on(&["Telegram", "telegram-desktop", "org.telegram.desktop"]),
        )
        .replace("@firefox@", &on(&["firefox", "firefox-developer-edition"]))
        .replace("@openrgb@", &on(&["openrgb"]))
        .replace("@nmtui@", &on(&["nmtui", "whiptail"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_folders_become_targets() {
        let dir = env::temp_dir().join(format!("shakkei-apps-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("apps/mpv")).unwrap();
        std::fs::create_dir_all(dir.join("apps/not-an-app")).unwrap();
        std::fs::write(dir.join("config.toml"), "borrow = 0.4").unwrap();
        std::fs::write(
            dir.join("apps/mpv/app.toml"),
            "template = \"mpv.conf\"\noutput = \"~/.config/mpv/colors.conf\"",
        )
        .unwrap();
        let config = Config::load(&dir.join("config.toml")).unwrap();
        assert_eq!(config.targets.len(), 1);
        assert_eq!(
            (config.targets[0].name.as_str(), &config.targets[0].base),
            ("mpv", &dir.join("apps/mpv"))
        );
        assert_eq!(config.rules().borrow, 0.4);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mistakes_are_reported() {
        let parse = |text: &str| Config::parse(text, Path::new("/"));
        assert!(parse("borow = 0.4").is_err());
        assert!(parse("borrow = 4").is_err());
        assert!(parse("spectrum = \"loud\"").is_err());
        let one = "[[target]]\nname = \"a\"\ntemplate = \"x\"\noutput = \"y\"\n";
        assert!(parse(one).is_ok());
        assert!(parse(&one.repeat(2)).is_err());
    }
}
