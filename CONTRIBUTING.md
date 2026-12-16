# Contributing to Stellaris Overseer

Thanks for helping. Bug reports, ideas and pull requests are all welcome. This page covers what a useful bug report includes, the project's ground rules, and how to build, test and release it.

## Reporting a bug

Open an issue and include:

- **Game version** (shown in the dashboard's header) and whether you use mods. Mods aren't supported yet, so say if any are on.
- **What you expected and what you saw.** A screenshot of the view helps.
- **The save, if you can.** A single-player save holds only game data, with the player recorded as "unknown". Saves are in `Documents\Paradox Interactive\Stellaris\save games`.

## Ground rules

These keep the tool safe to run next to the game. Pull requests that break them can't be merged.

- **Read-only.** Never write to the game folder or the save folders. Saves are copied to a temp folder and read from there.
- **Nothing outside the files.** Never read game memory, send input to the game, or parse event or story files.
- **No AI built in.** The tool produces text for people to paste wherever they like; it never calls a model itself.
- **No guessed numbers.** Values come from the save or from the installed game files. A field that's missing shows as "not found in save". Every save field the tool reads is documented in [docs/save-format.md](docs/save-format.md), with an example from a real save.
- **No game files in the repository.** Names, icons and art are read from the player's own install at run time, never shipped.

## Building

You need Rust (stable, 1.91 or newer) from [rustup.rs](https://rustup.rs) and the Steam version of Stellaris on Windows or macOS. On macOS, run `./target/release/stellaris-overseer ui` after building.

```powershell
git clone https://github.com/U-LF/Stellaris-Overseer.git
cd Stellaris-Overseer
cargo build --release
.\target\release\stellaris-overseer.exe ui
```

The dashboard is plain HTML, CSS and JavaScript in `crates/webui/assets`, with no build step. The files are built into the exe, so rebuild after changing them.

If the game or your saves aren't found automatically, run `stellaris-overseer config init` in the repository folder and edit the `stellaris-overseer.toml` it writes. That file is ignored by git.

## Tests and checks

Run all three before opening a pull request:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
```

- **Fixture saves:** the tests use the saves in `tests/fixtures` (a 2200 start and a 2264 mid-game).
- **The game install:** tests that need game files find the game through `STELLARIS_GAME_PATH`, the repository's `stellaris-overseer.toml`, or auto-detection, and skip themselves when there's none. The release build on GitHub runs without the game, so those tests only run on your machine.
- **Snapshot tests** use [insta](https://insta.rs). When an output change is intended, review and accept it with `cargo insta review` (install it with `cargo install cargo-insta`).

## Project layout

| Crate | Purpose |
|---|---|
| `crates/core` | Config, path detection, Clausewitz text parsing, typed IDs |
| `crates/save` | Safe save loading (temp copy, retry) and extraction into a snapshot |
| `crates/gamedata` | Game files: localisation, technologies, conditions, megastructures, art, cache |
| `crates/export` | Report building, Markdown and JSON rendering, `export.toml` |
| `crates/techtree` | Tech states for an empire, dangerous techs, text view, offline HTML page |
| `crates/webui` | Local web server and the dashboard |
| `crates/update` | New versions: asking GitHub for releases, the download, its checksum check, unpacking the macOS zip, and swapping the program |
| `crates/cli` | The `stellaris-overseer` command |

[docs/save-format.md](docs/save-format.md) documents every save field, formula and threshold the tool uses, with the game file or save field each comes from.

## Pull requests

- Keep each pull request to one change, and say what it changes for players.
- Start commit messages with a verb that says what changed for players ("Add …", "Fix …", "Show …"). A `feat:`, `fix:` or `refactor:` prefix is welcome but not needed: see [Commit messages](#commit-messages).
- New save fields go into [docs/save-format.md](docs/save-format.md) in the same pull request. Never guess what a field means; check it against a real save.
- Game patches can change save fields and rules. Say which game version you tested with.

## Commit messages

Write commit messages as plain sentences. The repository has a commit hook that adds the prefix for you when you commit, from the command line or GitHub Desktop:

| You write | Committed as |
|---|---|
| `Add intel ladder` | `feat: Add intel ladder` |
| `Fix wrong allies in war check` | `fix: Fix wrong allies in war check` |
| `Refactor the parser` | `refactor: Refactor the parser` |
| `CI/CD fixes` | `ci: CI/CD fixes` |
| `Update readme screenshots` (only docs changed) | `docs: Update readme screenshots` |

The first word decides: add, show, support, find, allow, enable → `feat`; fix, correct, resolve, prevent → `fix`; refactor, clean, rename, improve, polish, adjust, rework → `refactor`; speed, optimise → `perf`; docs, readme → `docs`; ci, workflow → `ci`; test → `test`; bump, release, version → `build`. Any other first word: a message that mentions a bug, crash or something wrong or broken gets `fix`; otherwise the files in the commit decide (only docs → `docs`, only `.github` → `ci`, only tests → `test`, only `Cargo.toml`/`Cargo.lock` → `build`, anything in the app → `feat`). Messages that already have a prefix, merges, reverts and `fixup!`/`squash!` commits are left as they are. The hook is [.githooks/commit-msg.py](.githooks/commit-msg.py); it needs Python, and without it the message is kept as written.

Switch it on once per clone:

```powershell
git config core.hooksPath .githooks
```

On macOS or Linux, also run `chmod +x .githooks/commit-msg`.

## Releases

Pushing a version tag builds and publishes a release with GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)):

```powershell
git tag v2
git push origin v2
```

In GitHub Desktop: open **History**, right-click the commit, choose **Create Tag…**, then **Push origin**.

- **Tags:** push the version however you like. Short tags are completed to three numbers, and the release uses the full tag:

  | You push | Released as |
  |---|---|
  | `v2` | `v2.0.0` |
  | `v2.1` | `v2.1.0` |
  | `v2.1.3` | `v2.1.3` (unchanged) |
  | `v3-beta` | `v3.0.0-beta`, as a pre-release |

  The short tag is replaced by the full one once the release is out, and the exe reports the same version. Pushing a tag again for a version that's already released from that commit just removes the duplicate tag. If the full version already exists on a different commit, the run stops and says so.
- **Your own copy:** the workflow can only remove the short tag on GitHub. To have your clone drop it too, and pick up the full tag, whenever you fetch (GitHub Desktop fetches by itself), run this once in the repository:

  ```powershell
  git config fetch.prune true; git config fetch.pruneTags true
  ```

  Fetching then also deletes any local tag that isn't on GitHub, so push a new tag right after creating it.
- **Tag a commit on `main`.** GitHub only lets the workflow create the full tag where the commit's workflow file matches `main`'s. Elsewhere the release keeps the tag you pushed, titled with the full version, and the run shows a warning.
- **Updates:** the workflow builds with `STELLARIS_OVERSEER_RELEASE=1`, which marks the exe as a release. Only such copies check for new versions and install them; a local `cargo build` never does. Copies people already have find a new release within 6 hours (anyone on a version from before the updater downloads once by hand), as long as it's published (not a draft or pre-release) and has the download for their system attached with GitHub's checksum, which GitHub adds by itself: `stellaris-overseer.exe` for Windows, `stellaris-overseer-macos.zip` for macOS. The updater takes the file named `stellaris-overseer` out of the macOS zip, so keep that name if you change how the zip is made.
- **What it does:** builds `stellaris-overseer.exe` on Windows, runs the tests (a failing test stops the release and removes the full tag it made), writes the release notes and attaches the exe to a new release. Next to it, it builds the macOS program for Apple Silicon and Intel, tests it, joins both into one universal program and adds it to the release as `stellaris-overseer-macos.zip`, so a macOS failure never holds up the Windows release.
- **Release notes:** [scripts/generate_release_notes.py](scripts/generate_release_notes.py) collects the commits and code changes since the previous release. With a `GEMINI_API_KEY` repository secret, Gemini turns them into plain-language notes for players; without one, or if the call fails, the notes list the commit messages by kind (features, fixes, improvements), sorted by their prefix or, for plain messages, their first word. Commits that only touch CI, docs, tests or the build are left out, and anyone else whose pull request is in the release is credited under **Contributors**.
