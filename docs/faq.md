# FAQ

## About the app

### Is it a mod? Does it affect achievements?

No. It's a separate program that runs next to the game, and nothing gets installed into Stellaris. It only reads your save files and the game's files and never changes them, so achievements aren't affected.

### Is it safe for my saves? Can it edit them?

Your saves are never changed: each one is copied to a temp folder and read from there. Editing saves is left out on purpose, so the app can never break a campaign. See [Safety](../README.md#safety).

### Does it use AI, or send my data anywhere?

There's no AI built in and no account. The dashboard runs on your own computer. The only connection is a check of GitHub's list of releases every 6 hours, which you can turn off; nothing about you or your saves is sent. The **Copy brief** button gives you your empire's state as text to paste into an AI chat yourself, if you want to.

### What does it cost?

Nothing. It's free and open source under the [MIT licence](../LICENSE).

### Is there a dark mode?

Yes. Press `O` for wire control and, under **Paper**, pick **Blackout**: charcoal pages with bone-coloured text. Your choice is remembered in the browser.

## Your game

### Which game versions does it support?

Stellaris 4.6.2 "Corona Borealis", also tested with 4.6.1, and saves from 4.5 "Cygnus". Each save is read the way its game version wrote it, and the header shows a warning when the save and your installed game differ. Game patches can change the save format, so expect an update to the app after major patches. Saves from before 4.0 can't be read.

### Does it work with mods or total conversions?

Only for names. Names a mod adds, such as those from a namelist mod, are read from the mods the save was played with, as long as they're still installed. Costs and rules come from the base game's files only, so anything else a mod adds or changes can be missing or come out wrong. A total conversion replaces most of the game, so a lot of it would be wrong.

### Does it work in multiplayer?

Yes. A multiplayer save opens like any other, and the first time it asks which empire is yours. Each player can open the same save and pick their own empire.

### Doesn't it show more than I'd know in-game about other empires?

By default, yes. Press `O` for wire control and, under **Other empires**, pick **Intel** to see only what your intel on them would show in-game, in the Empires view, on the map and in History. **Off** leaves them out of the Empires view and the history chart, and shows them grey and unnamed on the map.

### Why does the history chart start late or have dotted lines?

The game overwrites its old autosaves, so the app can only keep figures from saves that exist while it's open. It starts with the ones still in your save folder and adds each new one. Where more than three years lie between two saves, the line is dotted: it only joins them, and doesn't know what happened in between. Play with the app open and the lines stay solid. Wars, rebellions and other events go back to 2200 either way, because every save carries the game's own log.

### What happens to my history if I load an older save?

It follows the game you're playing now. Saves from the game you went back on are left out.

### Does it know which DLC I own?

It uses the DLC your save records. List any DLC you don't own in the [config](configuration.md#app-settings), so techs locked behind it are marked correctly.

### Does it work with Ironman saves?

It hasn't been tested yet: none of the test saves is an Ironman game. If an Ironman save doesn't load, please [open an issue](https://github.com/U-LF/Stellaris-Overseer/issues/new).

### Does it work in other languages?

The app is in English, and it shows names from the game's English files even if you play in another language.

## Your computer

### Which systems does it run on?

Windows 10/11, macOS (Apple Silicon and Intel) and 64-bit [Linux](install.md#linux), with the Steam version of the game.

### I don't play on Steam. Will it work?

Only the Steam version is tested. Setting the game folder and save folders in the [config](configuration.md#app-settings) may work for other versions.

### Why does Windows or macOS warn me when I open it?

The program isn't code-signed, so Windows shows an "unknown publisher" warning and macOS says Apple could not verify it. You only need to allow it once: see [Installing](install.md) for the steps.

### How do I update it?

You don't need to download it again. When a new version is out, a **Late edition** stamp appears in the masthead: click it and choose **Update now**. See [Updates](install.md#updates).

## Something's wrong

### It can't find my game or saves, or a save won't load

See [If something goes wrong](install.md#if-something-goes-wrong).

### I found a bug or have an idea

Please [open an issue](https://github.com/U-LF/Stellaris-Overseer/issues/new). [CONTRIBUTING.md](../CONTRIBUTING.md#reporting-a-bug) says what helps in a bug report. A save attached makes bugs much quicker to find.
