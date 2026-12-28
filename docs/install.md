# Installing and running

Stellaris Overseer is one program file. Nothing is installed into the game, and no account is needed.

## Windows

1. Get `stellaris-overseer.exe` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest).
2. Put it in any folder and double-click it.
3. The dashboard opens in your browser and follows your newest save. Keep the small console window open while you use it, and close it to stop.

The game folder and both save folders, the one in Documents and the Steam Cloud one, are found automatically.

Windows may show an "unknown publisher" warning the first time, because the exe isn't code-signed: choose **More info**, then **Run anyway**.

## macOS

Get `stellaris-overseer-macos.zip` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest), unzip it and move `stellaris-overseer` into a folder of its own, such as one in Documents, where updates can replace it. It runs on Apple Silicon and Intel Macs, and finds Steam in `~/Library/Application Support/Steam`, and the game and saves from there.

It isn't signed by Apple, so when you open it macOS says Apple could not verify it. That message has no Open button and comes back on every double-click until you allow the program once:

1. Double-click it and click **Done**, not Move to Trash.
2. Right away, open **System Settings → Privacy & Security**, scroll down to **Security** and click **Open Anyway** next to "stellaris-overseer" was blocked. Confirm with your password or Touch ID. The button only shows for about an hour after step 1: if it isn't there, double-click the program again.
3. Double-click it again and choose **Open Anyway**.

Or allow it from Terminal instead: type `xattr -d com.apple.quarantine ` (with a space at the end), drag the program onto the Terminal window to add its path, and press Return.

After that it opens with a double-click like any program: a Terminal window starts and the dashboard opens in your browser. Close the Terminal window to stop it. You allow each downloaded copy once: a new download, or unzipping the zip again, asks again, but versions the program installs itself with **Update now** don't.

## Linux

1. Get `stellaris-overseer-linux.zip` from the [latest release](https://github.com/U-LF/Stellaris-Overseer/releases/latest) and unzip it into a folder of its own in your home folder, where updates can replace it.
2. Open a terminal in that folder and run it:

   ```sh
   ./stellaris-overseer
   ```

   If it says "Permission denied", your unzip program dropped the mark that lets a file run: put it back with `chmod +x stellaris-overseer`.
3. The dashboard opens in your browser and follows your newest save. Keep the terminal open while you use it, and press Ctrl+C or close it to stop.

It runs on 64-bit PCs with Ubuntu 22.04, Mint 21, Debian 12, Fedora 36 or anything newer. Other distributions work when they have glibc 2.35 or newer (`ldd --version` shows yours).

It looks for the Steam version of the game in every Steam library, and for your saves, in these places:

| | |
|---|---|
| **Steam from your distribution or steampowered.com** | `~/.steam` and `~/.local/share/Steam` |
| **Steam from Flatpak or Snap** | their own folders, `~/.var/app/com.valvesoftware.Steam` and `~/snap/steam` |
| **Saves of the Linux version** | `~/.local/share/Paradox Interactive/Stellaris/save games`, and Steam Cloud |
| **Saves of the Windows version run through Proton** | its `Documents` folder in `steamapps/compatdata/281990` |

It's tested on Ubuntu and Linux Mint with Steam's own package and the game's Linux version. Flatpak, Snap and Proton are looked for, but nobody has reported back on them yet. For anything else, set the game folder and save folders in the [config](configuration.md#app-settings).

## Updates

You only download once. When a new version is out, the masthead shows a **Late edition** stamp. Click it (or press `E`) to see what's new, then **Update now**. Under **Updates** in that window you choose:

| | |
|---|---|
| **Ask** (default) | Checks every 6 hours and waits for you to click Update now. |
| **Auto** | Installs new versions as soon as they're out. A **Fresh edition** stamp then shows until you've opened what's new. |
| **Off** | Never checks. |

An update downloads the release from GitHub, checks it against GitHub's checksum, swaps the program and restarts the dashboard, and the page reloads by itself. Your saves aren't touched by an update, and a download that doesn't match GitHub's checksum is never installed.

On macOS and Linux it works the same way: the update replaces the program in the folder you unzipped it to and restarts it in the same terminal window, and macOS doesn't ask you to allow it again. Keep the program in a folder you can write to, such as one in Documents or your home folder, so the update can replace it.

The choice is kept in `%LOCALAPPDATA%\stellaris-overseer\update.json` (on macOS, `~/Library/Application Support/stellaris-overseer/`; on Linux, `~/.local/share/stellaris-overseer/`). You can also turn checking off with `[updates] check = false` in the [config](configuration.md#app-settings). Builds from source never check by themselves.

## Building from source

1. Install Rust (stable, 1.91 or newer) from [rustup.rs](https://rustup.rs). On Linux, also install a C compiler: `sudo apt install build-essential` on Debian, Ubuntu and Mint.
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

   On macOS or Linux, run `./target/release/stellaris-overseer ui`.

The program is a single file and can be copied anywhere. [CONTRIBUTING.md](../CONTRIBUTING.md) covers testing and the project's layout.

## If something goes wrong

**It can't find the game or your saves.** The message says where it looked. Run `stellaris-overseer config init` and set the game folder or save folders in the `stellaris-overseer.toml` it writes. See [Configuration](configuration.md#app-settings).

**A save won't load, with a message like "required field … not found in save".** The app reads saves from Stellaris 4.6 and 4.5. Saves from 4.0 to 4.4 aren't tested, and saves from before 4.0 can't be read. If the save is from 4.0 or later, please [open an issue](https://github.com/U-LF/Stellaris-Overseer/issues/new) with the save attached.

**It shows someone else's empire.** Press `O` to open wire control and pick your empire under whose side to see. Multiplayer saves ask once which empire is yours.

**Names show as raw keys, or numbers look wrong.** This usually means mods are on. Mods aren't supported yet, except for the names they add: the app reads definitions from the base game only. If a name shows as a raw key, check that the mod it comes from is still installed.

More answers are in the [FAQ](faq.md).
