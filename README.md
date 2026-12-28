<div align="center">

# Stellaris Overseer

**A read-only companion for Stellaris. It reads your saves and the game files and shows your whole empire on one local dashboard.**

Plan megastructures, find worlds to settle, check who would fight a war, read the galaxy map for threats and chokepoints, send your science ships where it pays, replay how the galaxy got here, and browse a tech tree that knows your save.

[![Stellaris 4.6.2](https://img.shields.io/badge/Stellaris-4.6.2%20Corona%20Borealis-8b1a1a)](#compatibility)
[![Platform: Windows, macOS and Linux](https://img.shields.io/badge/platform-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux%20%C2%B7%20Steam-1f1f1f)](#compatibility)
[![Rust 1.91+](https://img.shields.io/badge/rust-1.91%2B-b7410e?logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-c9a227)](LICENSE)
[![Read-only](https://img.shields.io/badge/saves-read--only-2d6a4f)](#safety)

**[Download](https://github.com/U-LF/Stellaris-Overseer/releases/latest)** · [Guide](docs/guide.md) · [FAQ](docs/faq.md) · [Roadmap](ROADMAP.md)

![Overview: alerts, resources, research, fleets and colonies at a glance](docs/screenshots/overview.png)

</div>

> **Unofficial fan project.** Not affiliated with, endorsed by or sponsored by Paradox Interactive.
> Stellaris is a trademark of Paradox Interactive AB. This tool ships no game files: names, icons and art are read
> from **your own** installed copy of the game at run time.

## Features

- **Live dashboard** that follows your newest save and autosave, in your empire's own flag colours, on light paper or the dark Blackout paper.
- **Needs attention:** resources running out, unstable colonies, idle research, empty jobs and more, by the game's own thresholds.
- **Economy and planets:** where every resource comes from and goes, each colony's state, and worlds worth settling or terraforming.
- **People and factions:** what is costing your factions approval and unity and how to fix it, every lever that pushes your pops toward your ethics, and where drift is taking them.
- **Megastructures:** what each one is worth, what to build next and the best place for it.
- **Empires and war check:** every empire's fleets and designs, and who would fight on each side if you declared war.
- **War chest:** whether you can afford a war: income now and at war, how long your stores last, what rebuilding your navy costs, and claims.
- **Galaxy map:** threats, chokepoints, wars and the blocs that would fight together, megastructures worth taking, space creatures and what hurts them, and what each fallen empire is like, what never to do near it, and when it can wake.
- **Science ships:** every dig, anomaly, astral rift and project, what it pays, what's a trap, and who should do what in which order.
- **History:** every empire's rise and fall as one chart, a map that plays through the years, your story in chapters, and what each war cost.
- **Research and tech tree:** real cost and time for your empire, whether you're ahead or behind empires your size, what each tech unlocks, and why some aren't available.
- **Your intel only:** show other empires only as far as your intel reaches in-game, or hide them.
- **Status brief:** copy your empire's state as text to paste into any AI chat, picking exactly which sections and parts go in, the map included, and how much of other empires it shows.
- **One-click updates** from inside the app.

| | |
|---|---|
| ![Map: threats](docs/screenshots/map-threats.png) **Galaxy map**: who to fortify against, watch or ignore. | ![War check](docs/screenshots/war-check.png) **War check**: who joins each side, and why. |
| ![History](docs/screenshots/history.png) **History**: every empire over time, in its own colours. | ![A war's cost](docs/screenshots/history-war.png) **What a war cost**: borders and figures before and after. |
| ![Science](docs/screenshots/map-science.png) **Science**: what your science ships can do, and a plan for your scientists. | ![A fallen empire](docs/screenshots/map-fallen.png) **Fallen empires**: what they are like, and what never to do. |
| ![Megastructures](docs/screenshots/megastructures.png) **Megastructures**: value stage by stage and where to build next. | ![Tech tree](docs/screenshots/tech-tree.png) **Tech tree**: a tech's cost, effects and dangers. |

Every view, with more screenshots, is in the **[guide](docs/guide.md)**.

## Getting started

**Windows**

1. Get `stellaris-overseer.exe` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest).
2. Put it in any folder and double-click it. If Windows says "unknown publisher", choose **More info**, then **Run anyway**.
3. The dashboard opens in your browser. Keep the small console window open while you use it, and close it to stop.

<details>
<summary><b>macOS</b> (Apple Silicon and Intel)</summary>

1. Get `stellaris-overseer-macos.zip` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest), unzip it and move `stellaris-overseer` into a folder of its own, such as one in Documents.
2. Double-click it. macOS says Apple could not verify it, because it isn't signed by Apple: click **Done**, not Move to Trash.
3. Right away, open **System Settings → Privacy & Security**, scroll down to **Security** and click **Open Anyway**. Confirm with your password or Touch ID.
4. Double-click it again and choose **Open Anyway**. A Terminal window starts and the dashboard opens in your browser.

You only allow it once. If the Open Anyway button isn't there, or you'd rather use Terminal, see [the full macOS steps](docs/install.md#macos).

</details>

<details>
<summary><b>Linux</b> (64-bit)</summary>

1. Get `stellaris-overseer-linux.zip` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest) and unzip it into a folder of its own in your home folder.
2. Open a terminal in that folder and run `./stellaris-overseer`. If it says "Permission denied", run `chmod +x stellaris-overseer` first.
3. The dashboard opens in your browser. Keep the terminal open while you use it, and press Ctrl+C to stop.

Which systems and which kinds of Steam work: [the full Linux notes](docs/install.md#linux).

</details>

No config is needed: the game and your saves are found automatically. When a new version is out, a **Late edition** stamp appears in the masthead; click it and choose **Update now**.

More: [building from source, updates and troubleshooting](docs/install.md).

## Compatibility

| | |
|---|---|
| **Game** | Stellaris **4.6.2 "Corona Borealis"** (also tested with 4.6.1), and saves from 4.5 "Cygnus". Expect an update after major patches. |
| **System** | Windows 10/11, macOS or Linux, with the Steam version of the game. |
| **Saves** | Single-player and multiplayer saves, and autosaves. In multiplayer it asks once which empire is yours. |
| **Mods** | Only the names they add are read. Otherwise not supported yet: definitions come from the base game only. |

## Safety

- **Your saves are never touched.** Each save is copied to a temp folder and read from there; a save still being written is retried.
- It never writes to the game folder or the save folders, never reads game memory, never sends input to the game, and never reads event or story files.
- **No account, no AI built in, and only one connection.** The web UI listens on `127.0.0.1` only. The downloaded program asks GitHub for the list of releases every 6 hours and downloads a new version when you update. Nothing about you or your saves is sent. Turn checking off with **OFF** in the edition window or `[updates] check = false` in the config. Builds from source never check by themselves. Nothing else leaves your PC unless you paste it somewhere.
- **No made-up numbers.** Values come from the save or from your installed game files. Anything missing shows as "not found in save". Field-by-field notes are in [docs/save-format.md](docs/save-format.md).

## Documentation

| | |
|---|---|
| [Installing and running](docs/install.md) | Windows, macOS, Linux, updates, building from source, and what to do if something goes wrong. |
| [Using the dashboard](docs/guide.md) | Every view and map layer, with screenshots, keyboard shortcuts and the status brief. |
| [FAQ](docs/faq.md) | Mods, multiplayer, Ironman, achievements, languages and more. |
| [Configuration and commands](docs/configuration.md) | `export.toml`, `stellaris-overseer.toml` and the command line. |
| [How the numbers are worked out](docs/how-it-works.md) | Where each value comes from, and the known limitations. |
| [Save format](docs/save-format.md) | Every save field, formula and threshold the app uses. |

## Roadmap

| | |
|---|---|
| ✅ **Done** | Dashboard, megastructure advisor, war check, tech tree, status brief, galaxy map, fallen empires, science and digs, history, macOS and Linux |
| 🔭 **On the horizon** | Ship design for a war, economy optimising |
| 🌌 **Uncharted territory** | Mods and total conversions |

The whole list, with what came when: [ROADMAP.md](ROADMAP.md).

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains what to include in a bug report, how to build and test the project, how it's laid out, and how releases are made.

## License

[MIT](LICENSE). Stellaris and its art, names and data belong to Paradox Interactive AB; this project contains none of them and reads them from your own installation.
