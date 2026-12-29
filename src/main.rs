mod color;
mod config;
mod firefox;
mod palette;
mod picture;
mod render;
mod view;

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use color::Rgb;
use config::Config;
use palette::{LightChoice, Palette, Rules, Spectrum, Terminal};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use view::View;

/// Prints a line. A closed pipe (`shakkei set ... | head`) must not stop the repainting halfway.
macro_rules! say {
    ($($t:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($t)*); }};
}

/// Borrowed scenery: colours for Shinkiro taken from the wallpaper.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Use another config file
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Take the colours of a wallpaper and repaint every enabled program
    Set {
        #[command(flatten)]
        source: Source,
        #[command(flatten)]
        choice: Choice,
        /// Only say what would change
        #[arg(long)]
        dry_run: bool,
    },
    /// Repaint with the last wallpaper, for example after editing a template
    Refresh,
    /// Print the palette and check its contrast
    Show {
        #[command(flatten)]
        source: Source,
        #[command(flatten)]
        choice: Choice,
        /// Print JSON instead of swatches
        #[arg(long)]
        json: bool,
    },
    /// List the programs from the config and the apps folder
    List,
    /// Write a first config with the programs found on this machine
    Init,
    /// Let the Firefox add-on ask for colours. Needed once
    Firefox,
    /// Print a built-in template, to use as a base for your own
    Template { name: Option<String> },
}

#[derive(Args)]
#[group(required = true, multiple = false)]
struct Source {
    /// Path to the wallpaper
    image: Option<PathBuf>,
    /// Take a colour instead, for example '#7650e2'
    #[arg(long)]
    color: Option<String>,
}

/// Overrides the config for one run.
#[derive(Args, Default)]
struct Choice {
    /// How the colour of the wallpaper sounds
    #[arg(long, value_enum)]
    spectrum: Option<Spectrum>,
    /// Which light of the wallpaper to take
    #[arg(long, value_enum)]
    light: Option<LightChoice>,
    /// Clear or calm terminal colours
    #[arg(long, value_enum)]
    terminal: Option<Terminal>,
    /// How much surfaces follow the wallpaper, 0 to 1
    #[arg(long, value_parser = parse_borrow)]
    borrow: Option<f64>,
}

impl Choice {
    fn over(&self, rules: Rules) -> Rules {
        Rules {
            light: self.light.unwrap_or(rules.light),
            spectrum: self.spectrum.unwrap_or(rules.spectrum),
            terminal: self.terminal.unwrap_or(rules.terminal),
            borrow: self.borrow.unwrap_or(rules.borrow),
        }
    }
}

fn parse_borrow(s: &str) -> Result<f64, String> {
    match s.parse::<f64>() {
        Ok(v) if (0.0..=1.0).contains(&v) => Ok(v),
        _ => Err("expected a number from 0 to 1".into()),
    }
}

/// Reads the source and returns it with the name it is remembered by.
fn look(source: &Source) -> Result<(View, String)> {
    match (&source.image, &source.color) {
        (Some(path), _) => {
            let path = fs::canonicalize(path)
                .with_context(|| format!("cannot find {}", path.display()))?;
            Ok((View::open(&path)?, path.to_string_lossy().into_owned()))
        }
        (_, Some(text)) => {
            let color = Rgb::parse(text)
                .with_context(|| format!("{text:?} is not a colour like #7650e2"))?;
            Ok((View::from_color(color), color.to_string()))
        }
        _ => bail!("give a wallpaper or --color"),
    }
}

fn apply(
    config: &Config,
    view: &View,
    wallpaper: &str,
    choice: &Choice,
    dry_run: bool,
) -> Result<bool> {
    let palette = Palette::new(view, choice.over(config.rules()));
    let context = render::context(&palette, wallpaper);
    let mut good = true;
    let mut reloads = Vec::new();
    for target in render::targets(config) {
        let output = config::resolve(&target.output, &target.base);
        let done = render::paint(target, &context, &output, dry_run);
        match done {
            Ok(true) => {
                say!(
                    "{:<10} {}{}",
                    target.name,
                    if dry_run { "would write " } else { "" },
                    output.display()
                );
                if let Some(command) = target.reload.as_ref().filter(|_| !dry_run) {
                    let child = Command::new("sh")
                        .arg("-c")
                        .arg(command)
                        .env("SHAKKEI_OUTPUT", &output)
                        .spawn();
                    reloads.push((&target.name, child));
                }
            }
            Ok(false) => say!("{:<10} unchanged", target.name),
            // One broken template must not leave the rest of the desktop unpainted.
            Err(e) => {
                good = false;
                eprintln!("{:<10} failed: {e:#}", target.name);
            }
        }
    }
    for (name, child) in reloads {
        match child.and_then(|mut c| c.wait()) {
            Ok(status) if status.success() => {}
            Ok(status) => {
                good = false;
                eprintln!("{name:<10} written, but its reload command failed ({status})");
            }
            Err(e) => {
                good = false;
                eprintln!("{name:<10} written, but its reload command did not start: {e}");
            }
        }
    }
    Ok(good)
}

fn show(view: &View, palette: &Palette, json: bool) -> Result<()> {
    if json {
        let light = |l: Option<view::Light>| {
            l.map(|l| serde_json::json!({ "hue": l.hue, "chroma": l.chroma }))
        };
        let mut map = serde_json::Map::new();
        map.insert("view".into(), serde_json::json!({ "main": light(view.main), "lantern": light(view.lantern), "bright": view.bright }));
        for (name, c) in palette.named() {
            map.insert(name.into(), c.to_string().into());
        }
        map.insert(
            "term".into(),
            palette
                .term
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .into(),
        );
        map.insert("glass".into(), palette.glass.into());
        map.insert("glass_window".into(), palette.glass_window.into());
        map.insert("light".into(), palette.light.into());
        say!("{}", serde_json::to_string_pretty(&map)?);
        return Ok(());
    }
    let swatch =
        |c: Rgb, w: usize| format!("\x1b[48;2;{};{};{}m{}\x1b[0m", c.0, c.1, c.2, " ".repeat(w));
    match (view.main, view.lantern) {
        (None, _) => say!("The view has no colour of its own, so the house is lit by Sumire.\n"),
        (Some(m), l) => say!(
            "Main light at {:.0} degrees{}\n",
            m.hue,
            l.map_or(String::new(), |l| format!(", a lantern at {:.0}", l.hue))
        ),
    }
    for (name, c) in palette.named() {
        say!("{}  {c}  {name}", swatch(c, 6));
    }
    say!();
    for row in palette.term.chunks(8) {
        say!("{}", row.iter().map(|&c| swatch(c, 6)).collect::<String>());
    }
    say!("\nglass {:.2}\n", palette.glass);
    for (name, got, least) in palette.checks(view) {
        say!(
            "{} {got:>5.1}  {name} (at least {least})",
            if got >= least { "ok " } else { "LOW" }
        );
    }
    Ok(())
}

fn run() -> Result<bool> {
    let cli = Cli::parse();
    let path = cli.config.unwrap_or_else(config::config_path);
    match cli.command {
        Cmd::Set {
            source,
            choice,
            dry_run,
        } => {
            let config = Config::load(&path)?;
            let (view, name) = look(&source)?;
            let good = apply(&config, &view, &name, &choice, dry_run)?;
            if !dry_run {
                render::write(&config::state_path(), &name)?;
            }
            Ok(good)
        }
        Cmd::Refresh => {
            let config = Config::load(&path)?;
            let last = fs::read_to_string(config::state_path())
                .context("nothing to repeat yet; run `shakkei set <wallpaper>` first")?;
            let source = match Rgb::parse(&last) {
                Some(_) => Source {
                    image: None,
                    color: Some(last),
                },
                None => Source {
                    image: Some(last.into()),
                    color: None,
                },
            };
            let (view, name) = look(&source)?;
            apply(&config, &view, &name, &Choice::default(), false)
        }
        Cmd::Show {
            source,
            choice,
            json,
        } => {
            let config = path.exists().then(|| Config::load(&path)).transpose()?;
            let (view, _) = look(&source)?;
            let rules = choice.over(config.map_or(Rules::default(), |c| c.rules()));
            show(&view, &Palette::new(&view, rules), json)?;
            Ok(true)
        }
        Cmd::List => {
            for t in &Config::load(&path)?.targets {
                say!(
                    "{:<4}{:<11}{}",
                    if t.enabled { "on" } else { "off" },
                    t.name,
                    t.output
                );
            }
            Ok(true)
        }
        Cmd::Init => {
            if path.exists() {
                bail!("{} already exists", path.display());
            }
            render::write(&path, config::starter())?;
            say!("{}", path.display());
            Ok(true)
        }
        Cmd::Firefox => {
            let program = std::env::current_exe().context("cannot find my own path")?;
            match firefox::connect(&config::home(), &program)? {
                firefox::Connected::Ready(file) => say!("{}", file.display()),
                firefox::Connected::Install { from, to } => say!(
                    "Run once as root:\n  sudo install -Dm644 '{}' {to}",
                    from.display()
                ),
            }
            let colors = firefox::colors_file(&Config::load(&path)?)?;
            if !colors.exists() {
                say!("No colours yet; run `shakkei set <wallpaper>`.");
            }
            Ok(true)
        }
        Cmd::Template { name: None } => {
            let all = render::BUILTIN.iter().chain(render::BACKGROUNDS);
            all.for_each(|(name, _)| say!("{name}"));
            Ok(true)
        }
        Cmd::Template { name: Some(name) } => {
            let mut all = render::BUILTIN.iter().chain(render::BACKGROUNDS);
            let found = all.find(|(n, _)| *n == name);
            let (_, text) =
                found.with_context(|| format!("there is no built-in template {name:?}"))?;
            let _ = write!(std::io::stdout(), "{text}");
            Ok(true)
        }
    }
}

fn answer_firefox() -> Result<bool> {
    let colors = firefox::colors_file(&Config::load(&config::config_path())?)?;
    firefox::answer(&colors, std::io::stdin().lock(), std::io::stdout().lock())?;
    Ok(true)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    let done = if firefox::is_calling(&args) {
        answer_firefox()
    } else {
        run()
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("shakkei: {e:#}");
            ExitCode::FAILURE
        }
    }
}
