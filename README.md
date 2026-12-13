<div align="center">

# Stellaris Overseer

**A read-only companion for Stellaris. It reads your saves and the game files and shows your whole empire on one local dashboard.**

Plan megastructures, find worlds to settle, check who would fight a war, and browse a tech tree that knows your save.
It also builds a status brief you can paste into any AI chat.

[![Stellaris 4.6.2](https://img.shields.io/badge/Stellaris-4.6.2%20Corona%20Borealis-8b1a1a)](#compatibility)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%20%C2%B7%20Steam-1f1f1f)](#compatibility)
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-b7410e?logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-c9a227)](LICENSE)
[![Read-only](https://img.shields.io/badge/saves-read--only-2d6a4f)](#safety)

![Overview: alerts, resources, research, fleets and colonies at a glance](docs/screenshots/overview.png)

</div>

> **Unofficial fan project.** Not affiliated with, endorsed by or sponsored by Paradox Interactive.
> Stellaris is a trademark of Paradox Interactive AB. This tool ships no game files: names, icons and art are read
> from **your own** installed copy of the game at run time.

## Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Compatibility](#compatibility)
- [Safety](#safety)
- [Getting started](#getting-started)
- [Usage](#usage)
- [The status brief](#the-status-brief)
- [Where the numbers come from](#where-the-numbers-come-from)
- [Configuration](#configuration)
- [Development](#development)
- [Known limitations and roadmap](#known-limitations-and-roadmap)
- [Contributing](#contributing)
- [License](#license)

## Features

| | |
|---|---|
| **Live dashboard** | Follows your newest save and autosave and refreshes within seconds of the game writing one. Eight views, keyboard driven (keys 1 to 8). |
| **Needs attention** | Alerts that follow the game's own thresholds: resources about to run out, war exhaustion in your wars, unstable or crime-ridden colonies, housing and amenity shortages, idle research, capacity over the limit, and pops idle while jobs stay open. Repeated problems collapse into one line. |
| **Economy** | Every resource's income and spending by source, which colonies make or use it, and your policies and edicts. |
| **Planets and new worlds** | Each colony's stability, housing, amenities, jobs, pops and districts. Worlds in your borders to settle now, to terraform first and into what, and the strongest worlds you could have. |
| **Megastructures** | Yours, stage by stage, with output, upkeep, value and payback. What to build next, ranked by value, with the best sites in your borders, your neighbours' and the rest of the galaxy, plus what's still locked and what unlocks it. |
| **Military** | Fleet power per fleet, hull mix, stations, civilian fleets, starbases and outposts. |
| **Empires and war check** | Every empire grouped as normal, fallen or marauder, with fleet power, hulls, ship designs and their loadouts, species and habitability, planets and resources. **War check** shows who would fight on each side if you declared war on one of them, following the game's own rules for federations, defensive pacts, guarantees, overlords and subjects. |
| **Research and tech tree** | What each tech costs *your* empire and how long it will take at your research income and speed bonuses. A left-to-right tech tree with real icons, which techs you can get, why some may be unavailable, what each tech does and unlocks, and for dangerous techs what the danger is. |
| **Status brief** | One click copies your empire's state as Markdown or JSON, ready to paste into any AI chat. Pick the sections; `export.toml` controls the detail. |
| **Offline tech tree page** | `techtree.html` is a single self-contained file that works without the app. |

## Screenshots

| | |
|---|---|
| ![Economy view](docs/screenshots/economy.png) **Economy**: pick a resource to see where it comes from and goes. | ![New worlds](docs/screenshots/new-worlds.png) **New worlds**: what to settle, what to terraform, what's strongest. |
| ![Megastructures](docs/screenshots/megastructures.png) **Megastructures**: value stage by stage and the best place to build next. | ![Military](docs/screenshots/military.png) **Military**: your order of battle. |
| ![War check](docs/screenshots/war-check.png) **War check**: who joins each side, and why. | ![Research](docs/screenshots/research.png) **Research**: real cost and time left, per area. |
| ![Tech tree](docs/screenshots/tech-tree.png) **Tech tree**: a tech's cost, effects and dangers. | ![Copy brief](docs/screenshots/copy-brief.png) **Copy brief**: Markdown or JSON for any AI chat. |

## Compatibility

| | |
|---|---|
| **Game version** | Stellaris **4.6.2 "Corona Borealis"** (also tested with 4.6.1). Other versions load, and the header shows a warning when the save and the installed game differ. Each game patch can change the save format, so expect to update the tool after major patches. |
| **Platform** | Windows 10/11 with the Steam version of the game. The game folder and save folders (Documents and Steam Cloud) are found automatically. |
| **DLC** | Uses the DLC the save records. List DLC you don't own in the config so locked techs are marked correctly. |
| **Mods** | **Not supported yet.** Definitions come from the base game only, so a modded game can show missing techs, raw names or wrong values. |
| **Saves** | Regular single-player saves and autosaves. Tested on a 2200 start, a 2264 mid-game and a 2303 late-game save, all regular (non-gestalt) empires. |

## Safety

- **Your saves are never touched.** Each save is copied to a temp folder and read from there; a save still being written is retried.
- It never writes to the game folder or the save folders, never reads game memory, never sends input to the game, and never reads event or story files.
- **No network, no account, no AI built in.** The web UI listens on `127.0.0.1` only. Nothing leaves your PC unless you paste it somewhere.
- **No made-up numbers.** Values come from the save or from your installed game files. Anything missing shows as "not found in save". Field-by-field notes are in [docs/save-format.md](docs/save-format.md).

## Getting started

**Download:** get `stellaris-advisor.exe` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest), put it in any folder and run it with `ui` (step 3). Windows may show an "unknown publisher" warning the first time, because the exe isn't code-signed: choose **More info**, then **Run anyway**.

**Build from source** with Rust instead:

1. Install Rust (stable, 1.80 or newer) from [rustup.rs](https://rustup.rs).
2. Build the app:

   ```powershell
   git clone https://github.com/U-LF/Stellaris-Overseer.git
   cd Stellaris-Overseer
   cargo build --release
   ```

3. Start the dashboard. It opens in your browser and follows your newest save:

   ```powershell
   .\target\release\stellaris-advisor.exe ui
   ```

   With the downloaded exe, run `.\stellaris-advisor.exe ui` in its folder.

The program is a single file, `stellaris-advisor.exe`, and can be copied anywhere. No config file is needed. To override a path, run `stellaris-advisor config init` and edit the `stellaris-advisor.toml` it writes (see [stellaris-advisor.example.toml](stellaris-advisor.example.toml)).

## Usage

Every command uses the newest save unless you pass `--save <file.sav>`. Add `-v` for more logging.

| Command | What it does |
|---|---|
| `ui` | Opens the dashboard in your browser (port 7878; change with `--port` or `[ui] port`). |
| `export [sections]` | Prints the status brief. Sections: `all` (default), or a comma-separated list of `economy`, `megastructures`, `research`, `planets`, `colonization`, `fleets`, `starbases`, `empires`. Options: `--format json`, `--copy` (to the clipboard), `--out file.md`. |
| `watch` | Waits for new saves and autosaves, then rewrites `output\empire_status.md` and `output\techtree.html`. Options: `--copy`, `--format json`, `--once`. |
| `tech <name>` | One technology: area, tier, cost, weight, prerequisites, what it leads to and unlocks, and whether your empire meets its conditions. Accepts part of the English name or the `tech_` key. `--json`, `--no-save`. |
| `techtree` | Writes the offline `output\techtree.html`. `--open` opens it, `--text` prints a text version (`--hide-researched` shortens it), `--out` picks the file, `--no-save` shows game data only. |
| `info` | Shows the save, game version, empire and player country. |
| `saves` | Lists the saves found, newest first. |
| `config` | Prints the resolved configuration. `config init` writes a config file. |
| `bench` | Times loading and parsing. A late-game save (76 MB of game state) loads in about 0.2 s. |

```powershell
stellaris-advisor export economy,megastructures --copy
stellaris-advisor tech "cold fusion"
stellaris-advisor techtree --open
```

### Dashboard tips

- **Keys:** `1`–`8` switch views, `/` searches, `Esc` closes, `?` shows every shortcut.
- Click anything for its details: a colony, a megastructure, an empire, a tech.
- The save box in the top bar pins an older save or goes back to following the newest.
- **Tech tree:** click a tech to light its path back to the start in gold and its next steps in blue. The round button on a card folds the branch after it. Drag to move, `Ctrl` + wheel to zoom, **Hide researched** shows only what you can still get.

## The status brief

**Copy brief** (or `export`) produces one document you can paste into any AI chat or keep for yourself. In order:

1. **Header and game setup**: empire, date, every galaxy setting and the DLC in use (always included).
2. **Economy**: stockpiles, monthly income and spending by source, net production per colony, policies and edicts.
3. **Megastructures**: yours with output, upkeep, value and the next stage's gain; what to build next with caps and best sites; what's still locked.
4. **Research**: research per month per area, current research with its cost for you and time left, offered techs, dangerous techs and why, traditions.
5. **Planets**: every colony, including pops being purged.
6. **New worlds**: what to settle, what to terraform first, the strongest worlds you could have.
7. **Fleets** and **Starbases**.
8. **Empires**: everyone you've met, federations, wars, who would fight on each side if you declared war on each one, species.

Markdown is the compact choice for chats (about 80,000 characters for a late-game empire). JSON holds the same content, compact on one line, for tools.

## Where the numbers come from

- **Recorded:** stockpiles, income and spending, colony stats, jobs, pops, fleet power, research progress, diplomacy, wars and megastructure stages are read straight from the save.
- **From the game files:** names, icons, tech prerequisites, costs, effects, megastructure stages and placement rules come from your installed game, read once per game version and cached.
- **Worked out for your empire:** a tech's cost and research time for you, habitability of worlds you haven't settled, megastructure output, cost, upkeep, build time and value, terraforming cost and time, and the war check. Each starts from the game's own files and rules and then applies your empire's modifiers, the way the game adds them up: researched techs (with repeatable levels), traditions, ascension perks, civics and origin, ethics, authority, policies, edicts, modifiers on your empire, and your council (each seat's bonus × its leader's skill, plus every councillor's and the ruler's traits). Where a number uses bonuses, the view or brief lists them by name.
- **Checked against the save:** computed habitability matches what the game records on your own colonies; research speed matches the progress between consecutive autosaves; megastructure upkeep matches the budget's Megastructures line; station output is calibrated from the save's own mining income.
- **Market value:** megastructure worth and payback are in trade, the market's currency, at today's prices from the save (the galactic market where you can trade, otherwise your internal market), before trade fees.

[docs/save-format.md](docs/save-format.md) documents every formula and threshold, with the game file or save field it comes from.

## Configuration

`export.toml` decides what the status brief includes: one switch per section and per detail, each with a comment. Changes apply on the next export or copy, with no restart.

```toml
[sections]
fleets = false              # leave fleets out entirely

[empires]
show_designs = true         # add every empire's ship designs and loadouts

[research]
show_researched_list = true # add the full list of researched techs
```

`stellaris-advisor.toml` (optional) holds paths and app settings: game folder, extra save folders, the web UI port, and the DLC you don't own:

```toml
[dlc]
not_owned = ['Nomads', 'Willpower']
assume_others_owned = true
```

The config is looked up in this order: `--config <path>`, `.\stellaris-advisor.toml`, next to the exe, then `%APPDATA%\stellaris-advisor\`.

**Game data cache:** parsed game files are cached in `%LOCALAPPDATA%\stellaris-advisor\cache`. The cache rebuilds by itself after a patch or DLC install, when a save from another game version is loaded, or when the tool's cache format changes. Deleting it is always safe; a rebuild takes well under a second.

## Development

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
```

Tests use the fixture saves in `tests/fixtures` and your installed game (set `STELLARIS_GAME_PATH` if it isn't found; tests that need the game skip themselves without it). Snapshot tests use [insta](https://insta.rs): review intended output changes with `cargo insta review`.

| Crate | Purpose |
|---|---|
| `crates/core` | Config, path detection, Clausewitz text parsing, typed IDs |
| `crates/save` | Safe save loading (temp copy, retry) and extraction into a snapshot |
| `crates/gamedata` | Game files: localisation, technologies, conditions, megastructures, art, cache |
| `crates/export` | Report building, Markdown and JSON rendering, `export.toml` |
| `crates/techtree` | Tech states for an empire, dangerous techs, text view, offline HTML page |
| `crates/webui` | Local web server and the dashboard (plain HTML, CSS and JS, no build step) |
| `crates/cli` | The `stellaris-advisor` command |

How tech availability is decided:

- **Prerequisites** come from `common/technology`.
- **Tier rule:** tiers 2 to 5 need 6 techs of the previous tier, counted per research area.
- **Conditions** (a tech's `potential`) are checked against what the save records: ethics, civics, origin, authority, government, traditions, ascension perks, researched techs, flags, country type and DLC. A tech that fails, or can't be decided from the save, is marked **"may not be available"** with the reason.
- **Unlocks** list the buildings, components, ships and edicts that name the tech as a prerequisite. Items added by inline scripts may be missing.

### Releases

Pushing a version tag builds and publishes a release with GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)):

```powershell
git tag v2
git push origin v2
```

- **Tags:** anything starting with `v`. `v2`, `v2.1` and `v2.1.0` all work, and the exe reports the tag as its version. A tag with a `-` in it, such as `v3-beta`, is published as a pre-release.
- **What it does:** builds `stellaris-advisor.exe` on Windows, runs the tests (a failing test stops the release), writes the release notes and attaches the exe to a new release.
- **Release notes:** [scripts/generate_release_notes.py](scripts/generate_release_notes.py) collects the commits and code changes since the previous tag. With a `GEMINI_API_KEY` repository secret, Gemini turns them into plain-language notes for players; without one, or if the call fails, the notes list the commit messages grouped by their prefix (`feat:`, `fix:`, `refactor:`).

## Known limitations and roadmap

- **Mods:** not supported yet. Planned: read the active playset, or at least warn when mods are enabled.
- **More saves:** gestalt, megacorp and other playstyles need testing as the player's own empire. Bug reports with a save attached are very welcome.
- **Game patches:** each patch can change save fields and rules; the tool is checked against 4.6.2.
- **Other empires' bonuses:** their species habitability uses their techs, traditions, perks, civics and ethics; their policies, edicts and council are not read.
- **Freshly conquered worlds:** the game can keep a pop group's old habitability for a while after a planet changes hands, so the app's value can differ there until the game updates it.

## Contributing

Issues and pull requests are welcome.

- **Bug reports:** include the game version, what you expected and what you saw, and attach the save if you can (a single-player save holds only game data, with the player recorded as "unknown").
- **Pull requests:** run `cargo test --workspace` and `cargo clippy --workspace --all-targets` first, and keep the read-only rules in [Safety](#safety).
- **New save fields:** document them in [docs/save-format.md](docs/save-format.md) with an example from a real save. Never guess a field's meaning.

## License

[MIT](LICENSE). Stellaris and its art, names and data belong to Paradox Interactive AB; this project contains none of them and reads them from your own installation.
