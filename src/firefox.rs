//! The Firefox add-on asks for colours through native messaging: Firefox starts `shakkei`,
//! takes one answer, and the program ends. Nothing stays in the background.

use crate::config::{resolve, Config};
use crate::render;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const ADDON: &str = "shakkei@elyxel.dev";
/// Where Firefox may find the host file: the user's `~/.mozilla` and the system folder.
const HOST_FILES: [&str; 2] = [
    ".mozilla/native-messaging-hosts/shakkei.json",
    "mozilla/native-messaging-hosts/shakkei.json",
];
const SYSTEM_HOST_FILE: &str = "/usr/lib/mozilla/native-messaging-hosts/shakkei.json";
/// Where the host file waits for root to copy it to the system folder.
const STAGED_HOST_FILE: &str = ".local/share/shakkei/native-messaging-hosts/shakkei.json";
/// The add-on sends `{}`. Anything long did not come from it.
const LONGEST_QUESTION: u32 = 64;

/// Firefox passes no command, only the path of the host file and the id of the add-on.
pub fn is_calling(args: &[OsString]) -> bool {
    matches!(args, [_, file, addon]
        if HOST_FILES.iter().any(|h| Path::new(file).ends_with(h)) && addon == ADDON)
}

/// What is left to do after `connect`.
pub enum Connected {
    /// Firefox already sees the host file.
    Ready(PathBuf),
    /// Root has to copy the staged file to the system folder.
    Install { from: PathBuf, to: &'static str },
}

/// Tells Firefox where `shakkei` is and that only our add-on may start it.
///
/// `~/.mozilla` is never created: its mere presence makes Firefox 147 and newer leave the
/// profile in `~/.config/mozilla` and start an empty one.
pub fn connect(home: &Path, program: &Path) -> Result<Connected> {
    let legacy = home.join(".mozilla").is_dir();
    let file = home.join(if legacy {
        HOST_FILES[0]
    } else {
        STAGED_HOST_FILE
    });
    let host = json!({
        "name": "shakkei",
        "description": "Colours of the wallpaper for Firefox",
        "path": program,
        "type": "stdio",
        "allowed_extensions": [ADDON],
    });
    render::write(&file, format!("{host:#}\n"))?;
    Ok(if legacy {
        Connected::Ready(file)
    } else {
        Connected::Install {
            from: file,
            to: SYSTEM_HOST_FILE,
        }
    })
}

/// The file the `firefox` target writes.
pub fn colors_file(config: &Config) -> Result<PathBuf> {
    match config.targets.iter().find(|t| t.name == "firefox") {
        Some(t) if t.enabled => Ok(resolve(&t.output, &t.base)),
        _ => bail!("the firefox target is not enabled in the config"),
    }
}

/// Answers one question with the colours. The question itself is dropped unread.
pub fn answer(colors: &Path, mut input: impl Read, mut output: impl Write) -> Result<()> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let size = u32::from_ne_bytes(size);
    ensure!(size <= LONGEST_QUESTION, "the question is too long");
    input.read_exact(&mut vec![0; size as usize])?;

    let text = fs::read_to_string(colors)
        .with_context(|| format!("no colours at {}; run `shakkei set`", colors.display()))?;
    let colors: Value = serde_json::from_str(&text)?;
    let colors = serde_json::to_vec(&json!({ "colors": colors["colors"] }))?;
    output.write_all(&u32::try_from(colors.len())?.to_ne_bytes())?;
    output.write_all(&colors)?;
    Ok(output.flush()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_firefox_with_our_addon_gets_an_answer() {
        let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
        let file = "/home/user/.mozilla/native-messaging-hosts/shakkei.json";
        assert!(is_calling(&args(&["shakkei", file, ADDON])));
        assert!(is_calling(&args(&["shakkei", SYSTEM_HOST_FILE, ADDON])));
        assert!(!is_calling(&args(&["shakkei", STAGED_HOST_FILE, ADDON])));
        assert!(!is_calling(&args(&["shakkei", file, "other@example.com"])));
        assert!(!is_calling(&args(&["shakkei", "set", "wall.jpg"])));
        assert!(!is_calling(&args(&["shakkei", "firefox"])));
    }

    #[test]
    fn one_question_one_answer() {
        let dir = std::env::temp_dir().join(format!("shakkei-firefox-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("firefox.json");
        let ask = |question: &[u8], size: u32| {
            let mut out = Vec::new();
            let input = [&size.to_ne_bytes()[..], question].concat();
            answer(&file, &input[..], &mut out).map(|()| out)
        };
        assert!(ask(b"{}", 2).is_err(), "no file yet");

        fs::write(&file, r##"{"colors": {"frame": "#101010"}, "images": 1}"##).unwrap();
        let out = ask(b"{}", 2).unwrap();
        let (size, body) = out.split_at(4);
        assert_eq!(
            u32::from_ne_bytes(size.try_into().unwrap()) as usize,
            body.len()
        );
        assert_eq!(body, br##"{"colors":{"frame":"#101010"}}"##);

        assert!(
            ask(b"", u32::MAX).is_err(),
            "a huge size reserves no memory"
        );
        assert!(ask(b"{", 2).is_err(), "a cut question");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_host_file_lets_in_one_addon() {
        let home = std::env::temp_dir().join(format!("shakkei-host-{}", std::process::id()));
        let program = Path::new("/usr/bin/shakkei");

        let Connected::Install { from, to } = connect(&home, program).unwrap() else {
            panic!("without ~/.mozilla the file must go to the system folder");
        };
        assert_eq!(to, SYSTEM_HOST_FILE);
        assert!(!home.join(".mozilla").exists());
        let host: Value = serde_json::from_str(&fs::read_to_string(from).unwrap()).unwrap();
        assert_eq!(host["path"], "/usr/bin/shakkei");
        assert_eq!(host["allowed_extensions"], json!([ADDON]));

        fs::create_dir(home.join(".mozilla")).unwrap();
        let Connected::Ready(file) = connect(&home, program).unwrap() else {
            panic!("an existing ~/.mozilla takes the file");
        };
        assert_eq!(file, home.join(HOST_FILES[0]));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_addon_asks_for_nothing_extra() {
        let addon: Value = serde_json::from_str(include_str!("../firefox/manifest.json")).unwrap();
        assert_eq!(addon["permissions"], json!(["nativeMessaging", "theme"]));
        assert_eq!(addon["browser_specific_settings"]["gecko"]["id"], ADDON);
        for key in [
            "host_permissions",
            "optional_permissions",
            "content_scripts",
            "web_accessible_resources",
        ] {
            assert!(addon.get(key).is_none(), "{key}");
        }
    }
}
