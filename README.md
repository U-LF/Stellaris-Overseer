# Stellaris Advisor (Stage 1)

A local, **read-only** tool for Stellaris (tested with 4.6.1 and 4.6.2 on Windows/Steam):

* **Status export**: your empire's state (economy, research, planets, fleets,
  starbases) as clean Markdown or JSON, ready to paste into an LLM chat.
* **Tech tree**: every technology with its state for your empire (researched,
  researching, current option, available, locked, may not be available), as an
  offline HTML page, a text view, or one tech at a time.
* **Web UI**: a local page with all of the above that refreshes when the game
  writes a new save.

## What it never does

* It never opens your original save. Each save is copied to a temp folder and
  read from there. A save that is still being written is retried.
* It never writes to the game folder or the save folders, never reads game
  memory, never sends input to the game, and never reads event/story files.
* It has no LLM integration and needs no network. The web UI listens on
  127.0.0.1 only.
* It does not invent numbers. Values come straight from the save. Names, costs,
  tiers and prerequisites come from your installed game files. Anything missing
  is shown as "not found in save". Field-by-field notes are in
  [docs/save-format.md](docs/save-format.md).

## Setup

1. Install Rust (stable, 1.80 or newer) from rustup.rs.
2. Build:

   ```powershell
   cargo build --release
   ```

   The program is `target\release\stellaris-advisor.exe`. You can copy it anywhere.
3. Optional: create a config file with your paths filled in:

   ```powershell
   .\target\release\stellaris-advisor.exe config init
   ```

   This writes `stellaris-advisor.toml` to the current folder. The game folder
   (Steam libraries) and save folders (Documents and Steam Cloud) are detected
   automatically, so the file is only needed to override something.
   `stellaris-advisor.example.toml` shows every setting.

The config file is looked up in this order: `--config <path>`, then
`.\stellaris-advisor.toml`, then next to the exe, then
`%APPDATA%\stellaris-advisor\`.

## Commands

The examples use `stellaris-advisor` for the exe. Every command uses the newest
save unless you pass `--save <file.sav>`.

| Command | What it does |
|---|---|
| `ui` | Opens the web UI in your browser (port 7878, change with `--port` or `[ui] port`). |
| `export [section]` | Prints the status export. Sections: `all` (default), `economy`, `research`, `planets`, `fleets`, `starbases`. Options: `--format json`, `--copy` (to the clipboard), `--out file.md`. |
| `watch` | Waits for new saves and autosaves, then rewrites `output\empire_status.md` and `output\techtree.html`. Options: `--copy`, `--format json`, `--once`. |
| `tech <name>` | One technology: area, tier, base cost, base weight, prerequisites (researched or not), what it leads to, what it unlocks, its conditions and whether your empire meets them. Accepts part of the English name or the `tech_` key. `--json`, `--no-save`. |
| `techtree` | Writes `output\techtree.html` (self-contained, works offline). `--open` opens it, `--text` prints a text version instead (`--hide-researched` shortens it), `--out` picks the file, `--no-save` shows game data only. |
| `info` | Shows the save, game version, empire and player country. |
| `saves` | Lists the saves found, newest first. |
| `config` | Prints the resolved configuration. `config init` writes a config file. |
| `bench` | Times loading and parsing. |

Add `-v` to any command for more logging.

Examples:

```powershell
stellaris-advisor export economy --copy
```

```powershell
stellaris-advisor tech "cold fusion"
```

```powershell
stellaris-advisor techtree --open
```

### The web UI

`stellaris-advisor ui` serves a page with six views (keys 1 to 6 switch them):

* **Overview**: a "Needs attention" list (low stability, housing or amenity
  shortages, unemployment, shrinking resources, idle research), resource
  stockpiles with their monthly change, current research, fleet power and
  colonies. Click anything to open its details.
* **Economy**: pick a resource to see where it comes from, where it goes and
  which colonies make or use it; megastructures, policies and edicts below.
* **Planets**: one card per colony with stability, housing, amenities and jobs
  meters. Click a card for jobs, pops, species, districts and construction.
* **Military**: fleet power per fleet, stations, civilian fleets, starbases
  and outposts.
* **Research**: current research, offered techs and what opens up next per
  area, traditions and ascension perks. Click a tech to open it in the tree.
* **Tech tree**: the same page as `techtree`, inside the app.

**Copy for AI chat** opens a dialog: tick the sections to include, pick
Markdown or JSON, then copy. The text is the same as `export` with those
sections, and follows `export.toml`. The views themselves always show
everything.

The page follows the newest save and updates within a couple of seconds of
the game saving. **Change save** in the sidebar pins an older save, or switches
back to following the newest. Editing `export.toml` while the UI runs takes
effect on the next copy.

Values are shown as recorded in the save. Where the save lacks something (for
example a tech's real cost after modifiers), the page shows what it has, such
as research points put in next to the base cost, instead of a guessed percentage.

### The tech tree page

One research area at a time, drawn as a tree that reads left to right. Every
tech shows its icon from the game files, with a small badge for its state
(researched, researching, offered now, locked or may not be available).
Each tech hangs off the requirement it builds on most directly (its
highest-tier requirement in that area), so a line always goes from a tech to
what it unlocks. Lines run only in the gaps between columns, with square
corners, and never cross a card. When a tech has more requirements than the
one its line comes from, a link badge on the card shows how many are still
missing, and its details list all of them. Techs that have no requirements in
the area and lead to nothing in it sit in a **Stand-alone techs** grid below
the tree.

Click a tech to see what it needs, what it leads to and what it unlocks. The
path back to its root lights up in gold, the next steps in blue, and other
requirements get a dashed gold outline. The round button at the end of a card
folds the techs after it into a "+N" pill. **Hide researched** leaves only
what you can still get. Drag the board to move around; zoom with the buttons
or Ctrl + mouse wheel. Search with `/`, close details with Esc. Techs your
empire may not be able to get are hidden unless you turn on **Show
unavailable**.

The icons are read from the game's `.dds` files once per game version, packed
into one image in the game-data cache, and embedded in the page, so the
exported `techtree.html` still works offline on its own.

## Choosing what the export includes: export.toml

`export.toml` (next to your config file, or wherever `export_config` in the config points; without one the built-in defaults apply) has
one switch per section and per detail, with a comment on each line. For example:

```toml
[sections]
fleets = false              # leave fleets out entirely

[economy]
show_colony_production = false

[research]
show_researched_list = true # add the full list of researched techs
```

Save the file. The next `export`, `watch` refresh or UI refresh uses it, with
no rebuild needed. Removed settings keep their default. A misspelled key is
reported as an error. `export <section>` and the UI's copy dialog include just
the chosen sections and keep your detail switches.

The Economy section includes stockpiles, income and expenses per month,
**income and expenses by source** (jobs, mining and research stations, trade,
megastructure upkeep, ...), owned megastructures and ones under construction,
net production per colony, and active policies and edicts. The save records
megastructure output inside other lines: for example, a Dyson Swarm's energy is
part of "Mining Deposits". The export explains this where it applies.

## How tech availability is worked out

* **Prerequisites** come from `common/technology`.
* **Tier rule** (from `common/technology/tier`): tiers 2 to 5 need 6 techs of
  the previous tier researched. The tool counts per research area, which fits
  every tech the game offered in the test saves.
* **Conditions** (a tech's `potential` block) are checked against what the save
  records: ethics, civics, origin, authority, government, traditions, ascension
  perks, researched techs, country and galaxy flags, policy flags, country type,
  and DLCs. A tech that fails is marked **"may not be available to this
  empire"** with the reasons. When a condition cannot be decided from the save,
  the tech is marked the same way and the tool says it could not check.
* **DLCs**: the save lists only the DLCs that game uses, not everything you own.
  List the DLCs you do **not** own in the config:

  ```toml
  [dlc]
  not_owned = ['Nomads', 'Willpower']
  assume_others_owned = true
  ```

* **Weights**: costs and weights are base values from the game files, shown as
  "base weight from game files, actual draw chance depends on modifiers". The
  tool does not recompute the game's modifier math.
* "Unlocks" lists the buildings, components, ships, edicts and so on that name
  the tech as a prerequisite in the game files. Items added through inline
  scripts may be missing.

## Game data cache

Parsed game files (localisation, technologies, scripted triggers, definitions)
are cached in `%LOCALAPPDATA%\stellaris-advisor\cache` (or `cache_dir` in the
config). The cache is rebuilt automatically when:

* the installed game files change (a patch or a DLC install), or
* a save from a different game version is loaded, or
* the tool itself changes its cache format.

Deleting the folder is always safe. A rebuild takes about 0.3 s.

## Development

```powershell
cargo test --workspace
```

The tests use the two fixture saves in `tests/fixtures` and your installed game.
Tests that need the game are skipped when it cannot be found (set
`STELLARIS_GAME_PATH` to point at it). Snapshot tests use
[insta](https://insta.rs). After an intended output change, review and accept
the new snapshots with `cargo insta review` (or set `INSTA_UPDATE=always` once).

Workspace layout:

| Crate | Purpose |
|---|---|
| `crates/core` | Config, path detection, Clausewitz text parsing, typed IDs |
| `crates/save` | Safe save loading (temp copy, retry) and extraction into a snapshot |
| `crates/gamedata` | Game files: localisation, technologies, conditions, unlocks, cache |
| `crates/export` | Report building and Markdown/JSON rendering, `export.toml` |
| `crates/techtree` | Tech states for an empire, text view, offline HTML page |
| `crates/webui` | Local web server and page |
| `crates/cli` | The `stellaris-advisor` command |
