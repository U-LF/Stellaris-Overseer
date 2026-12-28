# How the numbers are worked out

Every value comes from your save or from your installed game files. Anything the save doesn't have shows as "not found in save", never a guess. [save-format.md](save-format.md) documents every save field, formula and threshold, with the game file or save field it comes from.

## Where the numbers come from

- **Recorded:** stockpiles, income and spending, colony stats, jobs, pops, fleet power, research progress, diplomacy, wars and megastructure stages are read straight from the save.
- **From the game files:** names, icons, tech prerequisites, costs, effects, megastructure stages and placement rules come from your installed game, read once per game version and cached.
- **Worked out for your empire:** a tech's cost and research time for you, habitability of worlds you haven't settled, megastructure output, cost, upkeep, build time and value, terraforming cost and time, the war check, the war chest (logistics, the cost of rebuilding your navy and of claims), and where your research stands against empires your size (techs rated by their research cost, as the game rates technology). Each starts from the game's own files and rules and then applies your empire's modifiers, the way the game adds them up: researched techs (with repeatable levels), traditions, ascension perks, civics and origin, ethics, authority, policies, edicts, modifiers on your empire, and your council (each seat's bonus × its leader's skill, plus every councillor's and the ruler's traits). Where a number uses bonuses, the view or brief lists them by name.
- **Checked against the save:** computed habitability matches what the game records on your own colonies; research speed matches the progress between consecutive autosaves; megastructure upkeep matches the budget's Megastructures line; station output is calibrated from the save's own mining income; tech worth gives every country's own `tech_power`; logistics at war is scaled to the budget's Ships line.
- **Map advice:** who to fortify against, watch or ignore, which chokepoints and backups to hold, and which megastructures are worth taking are worked out from fleet power, borders, pacts, truces and the lanes between systems. The odds of the Great Khan, marauder raids and the voidworm plague follow the game's own events and your galaxy's settings. What you can do with each space creature is built into the app (worked out from the game's events beforehand, so the app never reads them) and checked against your empire's origin, civics and techs.
- **Science ships:** which digs, anomalies, rifts and projects there are, and how far each is, comes from the save; difficulty, prices, traits and relics from your game files. What each one pays is decided by the game's events, which the app doesn't read: that is built into the app, traced through the 4.6.2 scripts. How long a dig takes follows the game's rule (a ten-sided die every 90 days, plus level, bonuses and clues, against the difficulty), checked against 158 rolls recorded in real saves. The plan compares many orders for your scientists, counting trips, levels gained, traits, closing borders and old age.
- **History:** each save of the campaign you play is read once and its figures kept in a file of the app's own (see [Configuration](configuration.md#history)), because the game overwrites old autosaves. Events such as wars and rebellions come from the game's own log, which every save carries from 2200 on. A peace nobody won isn't in that log, so its date comes from the truce it left. What a treaty handed over is the difference between the borders in the saves just before and after it, when both are within three years. The story is put together from these facts by fixed rules.
- **Market value:** megastructure worth and payback are in trade, the market's currency, at today's prices from the save (the galactic market where you can trade, otherwise your internal market), before trade fees.

## How tech availability is decided

- **Prerequisites** come from `common/technology`.
- **Tier rule:** tiers 2 to 5 need 6 techs of the previous tier, counted per research area.
- **Conditions** (a tech's `potential`) are checked against what the save records: ethics, civics, origin, authority, government, traditions, ascension perks, researched techs, flags, country type and DLC. A tech that fails, or can't be decided from the save, is marked **"may not be available"** with the reason.
- **Unlocks** list the buildings, components, ships and edicts that name the tech as a prerequisite. Items added by inline scripts may be missing.

## Known limitations

- **Mods:** not supported, except for names: text a mod adds, such as empire, fleet and war names, is read from the mods the save was played with. Definitions come from the base game only.
- **Tested saves:** a 2200 start, a 2264 mid-game and a 2303 late-game save, and a 4.5.4 multiplayer save. The dashboard is also checked as 13 different empires from the late-game save.
- **More saves:** the dashboard has been checked to display correctly with hive minds, megacorporations, void dwellers, necrophages and other empire types as the player's own empire, but mostly from one game (plus one 4.5.4 multiplayer save). Bug reports with a save attached are very welcome.
- **Game patches:** each patch can change save fields and rules; the tool is checked against 4.6.2.
- **Map advice:** a guide, not a battle simulator. It weighs fleet power, borders, pacts, truces and the lanes between systems; admirals and system effects such as nebulae aren't counted.
- **Science plan:** averages, not promises: a run of bad rolls can add years. A trip counts as 1.6 months a jump, whatever your engines. Rifts are left out, because the save doesn't tell how long one will take. New finds and hires change the plan with the next save.
- **Other empires' bonuses:** their species habitability uses their techs, traditions, perks, civics and ethics; their policies, edicts and council are not read.
- **Freshly conquered worlds:** the game can keep a pop group's old habitability for a while after a planet changes hands, so the app's value can differ there until the game updates it.
