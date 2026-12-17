<div align="center">

# Stellaris Overseer

**A read-only companion for Stellaris. It reads your saves and the game files and shows your whole empire on one local dashboard.**

Plan megastructures, find worlds to settle, check who would fight a war, read the galaxy map for threats and chokepoints, and browse a tech tree that knows your save.
It also builds a status brief you can paste into any AI chat.

[![Stellaris 4.6.2](https://img.shields.io/badge/Stellaris-4.6.2%20Corona%20Borealis-8b1a1a)](#compatibility)
[![Platform: Windows and macOS](https://img.shields.io/badge/platform-Windows%20%C2%B7%20macOS%20%C2%B7%20Steam-1f1f1f)](#compatibility)
[![Rust 1.91+](https://img.shields.io/badge/rust-1.91%2B-b7410e?logo=rust)](https://www.rust-lang.org)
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
- [Roadmap](#roadmap)
- [Known limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

## Features

| | |
|---|---|
| **Live dashboard** | Follows your newest save and autosave and refreshes within seconds of the game writing one. Nine views, keyboard driven (keys 1 to 9). It prints in your empire's own flag colours, with your real flag pattern on the overview. |
| **Wire control** | The small table in the masthead: which save to read (follow the newest, or pick any save from a list by day), whose side to see (view the game as any empire; in multiplayer it asks once which empire is yours), and how things are shown (durations in years and months or in decimal years; other empires in full, only as far as your intel reaches, or hidden, in the Empires view and on the map). Its foot shows your version and how updates arrive. |
| **Needs attention** | Alerts that follow the game's own thresholds: resources about to run out, war exhaustion in your wars, unstable or crime-ridden colonies, housing and amenity shortages, idle research, capacity over the limit, and pops idle while jobs stay open. Repeated problems collapse into one line. |
| **Economy** | Every resource's income and spending by source, which colonies make or use it, and your policies and edicts. |
| **Planets and new worlds** | Each colony's stability, housing, amenities, jobs, pops and districts. Worlds in your borders to settle now, to terraform first and into what, and the strongest worlds you could have. |
| **Megastructures** | Yours, stage by stage, with output, upkeep, value and payback. What to build next, ranked by value, with the best sites in your borders, your neighbours' and the rest of the galaxy, plus what's still locked and what unlocks it. |
| **Military** | Fleet power per fleet, hull mix, stations, civilian fleets, starbases and outposts. |
| **Empires and war check** | Every empire grouped as normal, fallen or marauder, with fleet power, hulls, ship designs and their loadouts, species and habitability, planets and resources. **War check** shows who would fight on each side if you declared war on one of them, following the game's own rules for federations, defensive pacts, guarantees, overlords and subjects. With **Your intel only** on, each empire shows only what your intel on it would show in-game, with an intel ladder of what unlocks next. |
| **Galaxy map** | The whole galaxy from your save, in layers for what you're using it for. **Threats**: who to fortify against, who to watch and who to ignore, with fallen empires, marauders and the Great Khan in the picture. **Defence**: where your forts stand, which are defence ports, shipyards or anchorages, and the chokepoints and backups worth holding. **Politics**: wars and who is getting ready for one, with each side marked. **Resources**, **Megastructures** (worth taking or not), **Monsters** (strength, what hurts them, and what your empire can do with them) and **Gates** (wormholes, L-Gates, gateways). Click any system for what's in it and the safest route there. With other empires set to your intel only, the map shows just what your empire knows: unexplored systems without their lanes, empires you haven't met unnamed, and fleets you can't see as the game's word for them (Inferior, Superior…). |
| **Research and tech tree** | What each tech costs *your* empire and how long it will take at your research income and speed bonuses. A left-to-right tech tree with real icons, which techs you can get, why some may be unavailable, what each tech does and unlocks, and for dangerous techs what the danger is. |
| **Status brief** | One click copies your empire's state as Markdown or JSON, ready to paste into any AI chat. Pick the sections; `export.toml` controls the detail. |
| **Offline tech tree page** | `techtree.html` is a single self-contained file that works without the app. |
| **Updates** | When a new version is out, a **Late edition** stamp appears in the masthead. The edition window (`E`) shows what's new and installs it in one click: it downloads the release from GitHub, checks it against GitHub's checksum, swaps the program and restarts the dashboard, and the page reloads by itself. Choose to be asked first, to update automatically, or to never check. |

## Screenshots

| | |
|---|---|
| ![Economy view](docs/screenshots/economy.png) **Economy**: pick a resource to see where it comes from and goes. | ![New worlds](docs/screenshots/new-worlds.png) **New worlds**: what to settle, what to terraform, what's strongest. |
| ![Megastructures](docs/screenshots/megastructures.png) **Megastructures**: value stage by stage and the best place to build next. | ![Military](docs/screenshots/military.png) **Military**: your order of battle. |
| ![War check](docs/screenshots/war-check.png) **War check**: who joins each side, and why. | ![Research](docs/screenshots/research.png) **Research**: real cost and time left, per area. |
| ![Tech tree](docs/screenshots/tech-tree.png) **Tech tree**: a tech's cost, effects and dangers. | ![Copy brief](docs/screenshots/copy-brief.png) **Copy brief**: Markdown or JSON for any AI chat. |
| ![Wire control](docs/screenshots/wire-control.png) **Wire control**: pick the save, whose side to see, how things are shown, and how updates arrive. | ![Your intel only](docs/screenshots/intel.png) **Your intel only**: other empires as far as your intel reaches, and what unlocks next. |
| ![Updates](docs/screenshots/updates.png) **Updates**: a new version's notes, and Update now. | |

### The galaxy map

| | |
|---|---|
| ![Map: threats](docs/screenshots/map-threats.png) **Threats**: who to fortify against, watch or ignore, what to do next, and what's coming. | ![Map: defence](docs/screenshots/map-defence.png) **Defence**: your forts by role, and the chokepoints and backups to hold. |
| ![Map: politics](docs/screenshots/map-politics.png) **Politics**: every war and war plan, and who stands on which side. | ![Map: monsters](docs/screenshots/map-monsters.png) **Monsters**: how strong they are, what hurts them, and what your empire can do with them. |

### Your empire, your colours

The dashboard takes its colours from your empire's flag, and the overview shows your real flag pattern, whether it's stripes, a circle or a plain field. Red is kept for bad news only. These are four empires from the same game:

| | |
|---|---|
| ![United Nations of Earth: blue](docs/screenshots/colors-une.png) **United Nations of Earth**: a democracy in blue. | ![Saiiban Accord: green](docs/screenshots/colors-hive.png) **Saiiban Accord**: a hive mind in green. |
| ![Xanid Suzerainty: purple](docs/screenshots/colors-xanid.png) **Xanid Suzerainty**: purple on gold. | ![United Akkano Autocracy: orange](docs/screenshots/colors-akkano.png) **United Akkano Autocracy**: orange and violet. |

## Compatibility

| | |
|---|---|
| **Game version** | Stellaris **4.6.2 "Corona Borealis"** (also tested with 4.6.1). Saves from 4.5 "Cygnus" load too (checked with a 4.5.4 multiplayer save): the tool reads each save the way its game version wrote it. The header shows a warning when the save and the installed game differ. Each game patch can change the save format, so expect to update the tool after major patches. |
| **Platform** | Windows 10/11 with the Steam version of the game. The game folder and save folders (Documents and Steam Cloud) are found automatically. **macOS** (Apple Silicon and Intel) with the Steam version: Steam is found in `~/Library/Application Support/Steam`, and the game and saves from there. |
| **DLC** | Uses the DLC the save records. List DLC you don't own in the config so locked techs are marked correctly. |
| **Mods** | **Not supported yet.** Definitions come from the base game only, so a modded game can show missing techs, raw names or wrong values. |
| **Saves** | Single-player and multiplayer saves, and autosaves. In multiplayer it asks once which empire is yours. Tested on a 2200 start, a 2264 mid-game and a 2303 late-game save, and a 4.5.4 multiplayer save. The dashboard is also checked as 13 different empires from the late-game save, including hive minds, megacorporations and void dwellers. |

## Safety

- **Your saves are never touched.** Each save is copied to a temp folder and read from there; a save still being written is retried.
- It never writes to the game folder or the save folders, never reads game memory, never sends input to the game, and never reads event or story files.
- **No account, no AI built in, and only one connection.** The web UI listens on `127.0.0.1` only. The downloaded program asks GitHub for the list of releases every 6 hours and downloads a new version when you update. Nothing about you or your saves is sent. Turn checking off with **OFF** in the edition window or `[updates] check = false` in the config. Builds from source never check by themselves. Nothing else leaves your PC unless you paste it somewhere.
- **No made-up numbers.** Values come from the save or from your installed game files. Anything missing shows as "not found in save". Field-by-field notes are in [docs/save-format.md](docs/save-format.md).

## Getting started

**Download:** get `stellaris-overseer.exe` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest), put it in any folder and double-click it. The dashboard opens in your browser and follows your newest save; keep the small console window open while you use it, and close it to stop. Windows may show an "unknown publisher" warning the first time, because the exe isn't code-signed: choose **More info**, then **Run anyway**.

**macOS:** get `stellaris-overseer-macos.zip` from the same release, unzip it and move `stellaris-overseer` into a folder of its own, such as one in Documents, where updates can replace it. It runs on Apple Silicon and Intel Macs. It isn't signed by Apple, so when you open it macOS says Apple could not verify it. That message has no Open button and comes back on every double-click until you allow the program once:

1. Double-click it and click **Done**, not Move to Trash.
2. Right away, open **System Settings → Privacy & Security**, scroll down to **Security** and click **Open Anyway** next to "stellaris-overseer" was blocked. Confirm with your password or Touch ID. The button only shows for about an hour after step 1: if it isn't there, double-click the program again.
3. Double-click it again and choose **Open Anyway**.

Or allow it from Terminal instead: type `xattr -d com.apple.quarantine ` (with a space at the end), drag the program onto the Terminal window to add its path, and press Return.

After that it opens with a double-click like any program: a Terminal window starts and the dashboard opens in your browser. Close the Terminal window to stop it. You allow each downloaded copy once: a new download, or unzipping the zip again, asks again, but versions the program installs itself with **Update now** don't.

**Updates:** you only download once. When a new version is out, the masthead shows a **Late edition** stamp. Click it (or press `E`) to see what's new, then **Update now**. Under **Updates** in that window you choose:

| | |
|---|---|
| **Ask** (default) | Checks every 6 hours and waits for you to click Update now. |
| **Auto** | Installs new versions as soon as they're out. A **Fresh edition** stamp then shows until you've opened what's new. |
| **Off** | Never checks. |

On macOS it works the same way: the update replaces the program in the folder you unzipped it to and restarts it in the same Terminal window, and macOS doesn't ask you to allow it again. Keep the program in a folder you can write to, such as one in Documents, so the update can replace it. Your saves aren't touched by an update, and a download that doesn't match GitHub's checksum is never installed. The choice is kept in `%LOCALAPPDATA%\stellaris-overseer\update.json` (on macOS, `~/Library/Application Support/stellaris-overseer/`).

**Build from source** with Rust instead:

1. Install Rust (stable, 1.91 or newer) from [rustup.rs](https://rustup.rs).
2. Build the app:

   ```powershell
   git clone https://github.com/U-LF/Stellaris-Overseer.git
   cd Stellaris-Overseer
   cargo build --release
   ```

3. Start the dashboard. It opens in your browser and follows your newest save:

   ```powershell
   .\target\release\stellaris-overseer.exe ui
   ```

The program is a single file, `stellaris-overseer.exe`, and can be copied anywhere. No config file is needed. If it can't find the game or your saves, the message says where it looked and what to put in the config. To override a path, run `stellaris-overseer config init` and edit the `stellaris-overseer.toml` it writes (see [stellaris-overseer.example.toml](stellaris-overseer.example.toml)).

## Usage

Every command uses the newest save unless you pass `--save <file.sav>`. Add `-v` for more logging.

| Command | What it does |
|---|---|
| `ui` | Opens the dashboard in your browser (port 7878; change with `--port` or `[ui] port`). This is also what the exe does with no command, such as a double-click. |
| `export [sections]` | Prints the status brief. Sections: `all` (default), or a comma-separated list of `economy`, `megastructures`, `research`, `planets`, `colonization`, `fleets`, `starbases`, `empires`. Options: `--format json`, `--copy` (to the clipboard), `--out file.md`. |
| `watch` | Waits for new saves and autosaves, then rewrites `output\empire_status.md` and `output\techtree.html`. Options: `--copy`, `--format json`, `--once`. |
| `tech <name>` | One technology: area, tier, cost, weight, prerequisites, what it leads to and unlocks, and whether your empire meets its conditions. Accepts part of the English name or the `tech_` key. `--json`, `--no-save`. |
| `techtree` | Writes the offline `output\techtree.html`. `--open` opens it, `--text` prints a text version (`--hide-researched` shortens it), `--out` picks the file, `--no-save` shows game data only. |
| `info` | Shows the save, game version, empire and player country. |
| `saves` | Lists the saves found, newest first. |
| `config` | Prints the resolved configuration. `config init` writes a config file. |
| `update` | Checks GitHub for a newer version, shows what's new and installs it. `--check` only reports. Start the program again afterwards to use the new version. |
| `bench` | Times loading and parsing. A late-game save (76 MB of game state) loads in about 0.2 s. |

```powershell
stellaris-overseer export economy,megastructures --copy
stellaris-overseer tech "cold fusion"
stellaris-overseer techtree --open
```

### Dashboard tips

- **Keys:** `1`–`9` switch views, `O` opens wire control, `E` shows your version and what's new, `/` searches, `Esc` closes, `?` shows every shortcut.
- Click anything for its details: a colony, a megastructure, an empire, a tech.
- Wire control (the table at the top right, or `O`) pins an older save or goes back to following the newest, switches whose empire you see, and changes how durations and other empires are shown. Your display choices are remembered in the browser.
- **Map:** pick a layer on the left. Click a system, empire, move or creature to zoom to it; `Esc` closes the system card. **System names** under the key turns every name on.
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
- **Map advice:** who to fortify against, watch or ignore, which chokepoints and backups to hold, and which megastructures are worth taking are worked out from fleet power, borders, pacts, truces and the lanes between systems. The odds of the Great Khan, marauder raids and the voidworm plague follow the game's own events and your galaxy's settings. What you can do with each space creature is built into the app (worked out from the game's events beforehand, so the app never reads them) and checked against your empire's origin, civics and techs.
- **Market value:** megastructure worth and payback are in trade, the market's currency, at today's prices from the save (the galactic market where you can trade, otherwise your internal market), before trade fees.

**How tech availability is decided:**

- **Prerequisites** come from `common/technology`.
- **Tier rule:** tiers 2 to 5 need 6 techs of the previous tier, counted per research area.
- **Conditions** (a tech's `potential`) are checked against what the save records: ethics, civics, origin, authority, government, traditions, ascension perks, researched techs, flags, country type and DLC. A tech that fails, or can't be decided from the save, is marked **"may not be available"** with the reason.
- **Unlocks** list the buildings, components, ships and edicts that name the tech as a prerequisite. Items added by inline scripts may be missing.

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

`stellaris-overseer.toml` (optional) holds paths and app settings: game folder, extra save folders, the web UI port, the DLC you don't own, and whether to check for new versions:

```toml
[dlc]
not_owned = ['Nomads', 'Willpower']
assume_others_owned = true

[updates]
check = false               # never ask GitHub for new versions
```

The config is looked up in this order: `--config <path>`, `.\stellaris-overseer.toml`, next to the exe, then `%APPDATA%\stellaris-overseer\` (on macOS, `~/Library/Application Support/stellaris-overseer/`). A config from before the rename (`stellaris-advisor.toml`, or in `%APPDATA%\stellaris-advisor\`) is still read when there's no new one.

**Game data cache:** parsed game files are cached in `%LOCALAPPDATA%\stellaris-overseer\cache` (on macOS, `~/Library/Caches/stellaris-overseer/cache`). The cache rebuilds by itself after a patch or DLC install, when a save from another game version is loaded, or when the tool's cache format changes. Deleting it is always safe; a rebuild takes well under a second.

## Roadmap

Planned features, in no particular order. Ideas are welcome: open an issue.

| Planned | What it will do |
|---|---|
| **History** | Show how your empire has changed over the course of the game. |
| **Ship design for a war** | Suggest how to design your ships for a specific war, using the parts you have available. |
| **Economy optimising** | Show how to optimise and grow your economy. |

## Known limitations

- **Mods:** not supported. Definitions come from the base game only.
- **More saves:** the dashboard has been checked to display correctly with hive minds, megacorporations, void dwellers, necrophages and other empire types as the player's own empire, but mostly from one game (plus one 4.5.4 multiplayer save). Bug reports with a save attached are very welcome.
- **Game patches:** each patch can change save fields and rules; the tool is checked against 4.6.2.
- **Map advice:** a guide, not a battle simulator. It weighs fleet power, borders, pacts, truces and the lanes between systems; admirals and system effects such as nebulae aren't counted.
- **Other empires' bonuses:** their species habitability uses their techs, traditions, perks, civics and ethics; their policies, edicts and council are not read.
- **Freshly conquered worlds:** the game can keep a pop group's old habitability for a while after a planet changes hands, so the app's value can differ there until the game updates it.

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains what to include in a bug report, how to build and test the project, how it's laid out, and how releases are made.

## License

[MIT](LICENSE). Stellaris and its art, names and data belong to Paradox Interactive AB; this project contains none of them and reads them from your own installation.
