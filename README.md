# Shakkei 借景

Borrowed scenery: colours for a desktop, taken from the wallpaper within the limits of the house.

In a Japanese garden, shakkei means making the view beyond the fence part of the garden. Here the wallpaper is the view and [Shinkiro](https://github.com/Elyxel), my Quickshell shell, is the veranda. The light changes with the view. The house does not.

Status: 0.4.0. Linux, dark theme only. Written with [generative AI](#made-with-generative-ai).

## What stays and what is borrowed

Stays the same on every wallpaper:

- the lightness of every surface, so depth always reads the same way
- text in the colour of warm paper
- Sumire violet, the signature: the pointer and anything that waits for you
- red, which only ever means an error

Borrowed from the wallpaper:

- the hue of the accent. Every wallpaper keeps a colour of its own, but the further it is from Sumire, the quieter it gets: blue is deep, orange is muted like wood or tea, green is sage, pink and red turn to plum
- half of the tint of dark surfaces, mixed with the violet ink of the house
- the density of glass: brighter wallpaper, denser glass
- a lean of up to 8 degrees for the terminal colours

A wallpaper without colour is lit by Sumire itself.

The tests walk through 64,800 combinations of hue, saturation, brightness, borrowing and spectrum and fail if any text drops below its contrast limit.

## Install

You need Linux and [Rust](https://rustup.rs).

```sh
git clone https://github.com/Elyxel/shakkei
cd shakkei
cargo install --path .
shakkei init
shakkei set ~/Pictures/wallpaper.jpg
```

`init` writes `~/.config/shakkei/config.toml` and switches on the programs it finds. Everything else is one command in the script that changes your wallpaper.

| Command | What it does |
| --- | --- |
| `shakkei set <image>` | repaints every enabled program |
| `shakkei set --color '#7650e2'` | the same from one colour, for live wallpapers |
| `shakkei refresh` | repeats the last one, after editing a template |
| `shakkei show <image>` | prints the palette and its contrast, `--json` for scripts |
| `shakkei list` | shows every connected program |
| `shakkei firefox` | lets the Firefox add-on ask for colours, needed once |
| `shakkei template kitty` | prints a built-in template to start your own from |

### Settings

All of them live at the top of `config.toml`. The same names work as flags for one run, for example `shakkei show wall.jpg --spectrum violet`.

| Setting | Values |
| --- | --- |
| `spectrum` | `gentle` as described above, `free` for the colour nearly as it is, `violet` for indigo to plum on any wallpaper |
| `borrow` | 0 to 1, how much dark surfaces follow the wallpaper |
| `terminal` | `calm`: red and green full, blue leaning to violet, yellow and cyan quieter. `clear`: all six at full strength |
| `light` | `main`, or `lantern` for a small warm light far away, when there is one |

## Programs

**Shinkiro** reads `colors.json` as before: the old names are all there, new ones follow them.

**Hyprland**: `colors.lua` returns a table. The first fields are ready to use:

```lua
hl.config({
    general = { col = { active_border = c.border, inactive_border = c.border_idle } },
    decoration = { shadow = { color = c.shadow_soft } },
    misc = { background_color = c.empty },
})
```

**hyprlock**: source `hyprlock-colors.conf`; `$border`, `$border_check`, `$border_fail` and `$field` fit an `input-field`.

**Kitty**: put `include themes/shakkei.conf` into `kitty.conf` and remove an older theme include.

**Zed**: choose the theme "Shakkei" once. It expects a blurred, slightly transparent window.

**Neovim**: works alone and with LazyVim, including the status line. In LazyVim, add `lua/plugins/shakkei.lua`:

```lua
return {
  { "LazyVim/LazyVim", opts = { colorscheme = "shakkei" } },
}
```

Open windows repaint by themselves. The background is left to the terminal; `vim.g.shakkei_solid = true` paints it.

**Telegram Desktop**: Settings, Chat Settings, Choose from file, then pick `~/.local/share/shakkei/shakkei.tdesktop-theme`. Telegram watches that file and repaints by itself. It shows no name under a theme that comes from a file.

The theme brings a picture for the chats, drawn in the colours of the wallpaper. `background` in the config chooses it:

| Value | Picture |
| --- | --- |
| `builtin:night` | the moon, a pine, a boat with a lantern on the lake |
| `builtin:pond` | rings on still water with a trace of moonlight, the quietest one |
| `builtin:mist` | hills in the mist and a house with lit windows |
| a path | your own SVG, a template like any other |

Remove the line to keep the background chosen in Telegram. Telegram crops the picture from the middle to fit the window, so keep what matters near the centre.

**Firefox** needs our own small add-on, see [below](#firefox).

**nmtui, whiptail**: set `NEWT_COLORS_FILE=~/.config/newt/shakkei` (with the full path) in your session environment. `sudo` drops it; the terminal palette stays readable even then.

**OpenRGB**: list your devices under `[target.vars]`. They are painted in one call.

## Firefox

The add-on in `firefox/` paints the browser window and does nothing else. It needs no daemon: when you come to a Firefox window or switch a tab, it starts `shakkei` for a few milliseconds, takes the colours and repaints if they changed. Nothing runs in between.

1. Install [Shakkei from addons.mozilla.org](https://addons.mozilla.org/firefox/addon/shakkei/).
2. Let Firefox ask `shakkei` for colours:

```sh
shakkei firefox
```

`shakkei firefox` never creates `~/.mozilla`: Firefox 147 and newer would take it for an old installation and start with an empty profile. Without that folder the command prints one `sudo install` line for `/usr/lib/mozilla/native-messaging-hosts/shakkei.json`; run it too.

If nothing changes, check that `shakkei list` shows the `firefox` target as enabled.

### Start page

`firefox/userContent.css` puts the same quiet night behind the start page. The scene in it is grey and takes its hue from the theme, so it follows the wallpaper without another file, permission or process.

1. In `about:config`, set `toolkit.legacyUserProfileCustomizations.stylesheets` to `true`.
2. Copy the file into the `chrome` folder of your profile. `about:support` shows where the profile is; create `chrome` if it is missing. If you have a `userContent.css` already, add the text to it.
3. Restart Firefox.

### What the add-on may do

- Two permissions: `theme` and `nativeMessaging`. It has no access to sites, addresses or titles of tabs, history or the network.
- It takes only colours like `#7650e2` from the answer and drops everything else.
- Firefox lets only this add-on start `shakkei`. In that mode the program reads its config and one file with colours, writes nothing and ignores what it was asked.

Context menus keep the colours of the GTK theme, because Firefox does not let add-ons paint them. To disconnect completely, remove the add-on in `about:addons` and delete the host file `shakkei.json`, in `~/.mozilla/native-messaging-hosts/` or `/usr/lib/mozilla/native-messaging-hosts/`.

## Your own programs

Put a folder into `~/.config/shakkei/apps/`. The folder is the program: an `app.toml` and its template. There is nothing to register, and such a folder can be shared as it is.

```
~/.config/shakkei/apps/mpv/
  app.toml
  colors.conf
```

```toml
# app.toml
template = "colors.conf"
output = "~/.config/mpv/colors.conf"
reload = "true"            # optional, any shell command
```

Templates use [minijinja](https://docs.rs/minijinja) syntax. Every colour is a string like `#7650e2`.

```
background {{ surface }}
accent     {{ accent }}
half clear {{ accent|alpha(0.5) }}      #rrggbbaa
blended    {{ accent|mix(surface, 0.3) }}
bare       {{ accent|strip }}           rrggbb
numbers    {{ accent|rgb }}             r, g, b
terminal   {{ term.color4 }}
glass      {{ glass }}
```

Conditions and loops work too: `{% if glass > 0.9 %}`, `{% for name, value in term|items %}`.

`shakkei show --json` lists all names. `md3` holds Material You names, so a template written for matugen needs only its names changed: `{{ colors.primary.default.hex }}` becomes `{{ md3.primary }}`.

## Development

```sh
cargo test
```

A new version of the add-on goes to addons.mozilla.org from the root of the repository, after raising `version` in `firefox/manifest.json`. The API keys come from the [developer hub](https://addons.mozilla.org/developers/addon/api/key/) and are read from `WEB_EXT_API_KEY` and `WEB_EXT_API_SECRET`:

```sh
npx web-ext lint --source-dir firefox --ignore-files userContent.css
npx web-ext sign --channel listed --source-dir firefox --ignore-files userContent.css \
    --amo-metadata amo/metadata.json --artifacts-dir target/amo --approval-timeout 0
```

## Made with generative AI

Shakkei was made with generative AI: **Claude by Anthropic**. Elyxel set the direction and made the decisions; the code, templates, artwork and texts were written together with Claude.

## License

[MIT](LICENSE) © Elyxel
