# Configuration and commands

No config file is needed: the program finds the game and your saves by itself on Windows, macOS and Linux. The two files below are for when you want to change something.

## The status brief

`export.toml` decides what the [status brief](guide.md#the-status-brief) includes: one switch per section and per detail, each with a comment. Changes apply on the next export or copy, with no restart.

```toml
[sections]
fleets = false              # leave fleets out entirely

[empires]
show_designs = true         # add every empire's ship designs and loadouts

[research]
show_researched_list = true # add the full list of researched techs
```

## App settings

`stellaris-overseer.toml` (optional) holds paths and app settings: game folder, extra save folders, the web UI port, the DLC you don't own, whether to check for new versions, and whether to record history. Run `stellaris-overseer config init` to write one, and see [stellaris-overseer.example.toml](../stellaris-overseer.example.toml) for every setting.

```toml
[dlc]
not_owned = ['Nomads', 'Willpower']
assume_others_owned = true

[updates]
check = false               # never ask GitHub for new versions

[history]
record = false              # keep nothing from the saves
```

The app uses the DLC your save records. List DLC you don't own under `not_owned`, so locked techs are marked correctly.

The config is looked up in this order: `--config <path>`, `.\stellaris-overseer.toml`, next to the exe, then `%APPDATA%\stellaris-overseer\` (on macOS, `~/Library/Application Support/stellaris-overseer/`; on Linux, `~/.config/stellaris-overseer/`). A config from before the rename (`stellaris-advisor.toml`, or in `%APPDATA%\stellaris-advisor\`) is still read when there's no new one.

## Game data cache

Parsed game files are cached in `%LOCALAPPDATA%\stellaris-overseer\cache` (on macOS, `~/Library/Caches/stellaris-overseer/cache`; on Linux, `~/.cache/stellaris-overseer/cache`). The cache rebuilds by itself after a patch or DLC install, when a save from another game version is loaded, or when the tool's cache format changes. Deleting it is always safe; a rebuild takes well under a second.

## History

The game overwrites its old autosaves, so while the dashboard is open it reads each save of the campaign it shows once and keeps the figures. The [History page](guide.md#history) draws its chart, map and story from them.

- **Where:** one file per campaign in `%LOCALAPPDATA%\stellaris-overseer\history` (on macOS, `~/Library/Application Support/stellaris-overseer/history`; on Linux, `~/.local/share/stellaris-overseer/history`), or the folder set with `[history] dir`. A save takes about 25 KB, so a 200-year game with two autosaves a year comes to roughly 10 MB.
- **What:** every empire's strength, borders, wars, federations and rulers; your own economy, colonies, fleets, factions, leaders and techs; and the game's own event log.
- **Only while the app is open.** When it starts it catches up on the saves still in the folder. Autosaves the game overwrote in the meantime are missing.
- **Loading an older save and playing on:** your history follows the game you're in now. What you played before going back is left out, and the app tells the two apart by the game's own event log. If you load a save from the game you left, the history follows that one instead.
- **When something's in the way:** if the file can't be written (a full disk, or another program holding it), the page says so and the app tries again every minute. No save is given up on because of it. The folder can't be inside the game's own folders.
- **Turning it off:** `[history] record = false`. Nothing new is recorded then; what's already recorded is kept, and still shown for the saves that are in it. Deleting a history file is safe for your saves, but figures from overwritten autosaves can't be recovered.

Saves opened from outside your save folders aren't recorded. The History page still tells their story from the game's own log, without lines.

## Commands

Double-clicking the program opens the dashboard. From a terminal it also takes commands. Every command uses the newest save unless you pass `--save <file.sav>`. Add `-v` for more logging.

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
