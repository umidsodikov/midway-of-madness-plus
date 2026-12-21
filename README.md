<p align="center"><img src="logo/logo_128.png" alt="Midway of Madness Plus logo" width="96"></p>

# Midway of Madness Plus

A live helper for the Dota 2 **Midway of Madness** event. It follows your game and tells you which hero to pick,
what to build, what to buy or re-roll in each shop, and which skill to level next, with a small overlay on top of the game.

**[Download the latest release](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest)**, unzip it and
run `Midway of Madness Plus.exe`. Windows 10/11 only.

![The advisor window during a run](docs/screenshots/main-window.png)

## Features

**Before the run**
- **Pick a hero**: the five best heroes for the allies already chosen, with the reason for each.
- **Hero tips**: skill order, souvenirs and augments to look for, and which of them go together.

**In the shop**
- **Shop advice**: every card marked BUY, PIN, MAYBE or skip, within your gold budget, and when a re-roll is worth it.
  The plan stays put until you re-roll or open the next shop.
- **Stars on Dota's own shop**: the same labels drawn right on the cards. Clicks go through to the game.
- **Augments**: which ones to buy, which fit your souvenirs and items, and which item to socket them into.
- **Reward screens**: which reward to take from the event's NPCs.

**During the run**
- **Target build** for your hero, how far along each item is and what it still needs.
- **In-game overlay** with the shop plan, and small pop-ups for the hero pick and for skill points to spend.
- **Team view**: team strengths and weaknesses. Click a teammate in the game and their items are read from the screen,
  so aura items they already carry are not suggested to you.
- **Boss prep** for the next fight.

**After the run**
- **Collection**: antiques and souvenirs are marked as soon as you get them. Souvenirs are grouped like the in-game list:
  the general and flexible pool first, then one card per hero with that hero's own souvenirs and how many you have.
- **Achievements**: hold the mouse over an achievement on the event's Achievements screen and the app copies your progress:
  heroes won with on level 5+, antiques built, souvenirs collected. Heroes you still need go up in the pick suggestions.
- **Run history** and **My stats**: your own results, shown only to you.
- **Antiques** tab with every recipe.

Every feature can be turned on or off in **Settings**.

**Learns from real runs**: souvenir and augment advice comes from event replays. A job in this repository reads new
public event replays every few hours, and the app downloads the results by itself, so the advice keeps improving.

**Replay model**: items, souvenirs and augments are ranked by a model trained on those replays. It compares each player
with their own team, counts harder runs more, and looks at all choices together, so an item isn't credited for the
souvenir that came with it. Each player is judged on what their hero's role does (damage, healing, tanking,
staying alive) and on how fast the team cleared the rounds. You can turn it off in Settings.

## Screenshots

### Pick a hero
<img src="docs/screenshots/overlay-pick.png" alt="Pop-up with the three best heroes on the pick screen" width="390"><br>
<img src="docs/screenshots/pick-a-hero.png" alt="Pick a hero card with the top five heroes" width="520">

### Stars on Dota's shop
<img src="docs/screenshots/stars-on-shop.png" alt="BUY, PIN and MAYBE frames drawn on the in-game shop" width="760">

### Shop map and in-game overlay
<img src="docs/screenshots/shop-map.png" alt="Shop map in the advisor window" width="440"> <img src="docs/screenshots/overlay-shop.png" alt="Shop overlay in game" width="330">

### Target build
<img src="docs/screenshots/target-build.png" alt="Target build with the parts each item needs" width="540">

### Skill order
<img src="docs/screenshots/overlay-skill.png" alt="Skill point pop-up" width="360"><br>
<img src="docs/screenshots/skills.png" alt="Skills card with the next levels" width="540">

### Reward screens
<img src="docs/screenshots/reward-pick.png" alt="PICK star on a reward screen" width="700">

### Hero tips and team strength
<img src="docs/screenshots/hero-tips.png" alt="Hero tips card" width="400"> <img src="docs/screenshots/team-strength.png" alt="Team strength bars" width="380">

### Antiques
<img src="docs/screenshots/antiques-shop.png" alt="Antiques grid with recipe detail" width="760">

### Souvenir collection by hero
<img src="docs/screenshots/souvenirs-by-hero.png" alt="Souvenir collection with one card per hero" width="609">

### Settings
<img src="docs/screenshots/settings.png" alt="Settings with a switch for each feature" width="760">

## Setup

1. Download the zip from [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases), unzip it anywhere
   and keep the folders together.
2. Add the Dota 2 launch option in Steam (without it Dota sends no game data):
   **Library** > right-click **Dota 2** > **Properties...** > **General** > **Launch Options**, and type
   `-gamestateintegration`. If the box already has options, add it at the end after a space.
3. Start **`Midway of Madness Plus.exe`**. On first start it finds Dota 2 and installs the game-data file. If Dota was
   already running, restart it once. The Setup panel checks each step (green = done).
4. In Dota, set **Display Mode** to **Borderless Window** (Settings > Video) so the overlay can show on top.

Then just play: your hero is detected from the game. Right-click the tray icon for options or to quit.

| Hotkey | Effect |
|---|---|
| Ctrl+Alt+O | show or hide the overlay |
| Ctrl+Alt+R | read the shop again |

## Help collect replay data

Anyone with a GitHub account can help the advice get better, at no cost and without leaving a PC on:

1. **Fork** this repository.
2. In your fork, open the **Actions** tab and enable workflows.

Your copy then reads event replays every few hours as well, and the main project adds your results after checking them.
That's all: nothing to install and no keys needed.

## FAQ

**Is it safe to use?** It uses only what Dota 2 sends through Valve's official
[Game State Integration](https://developer.valvesoftware.com/wiki/Counter-Strike:_Global_Offensive_Game_State_Integration)
and what is visible on your screen. It does not read game memory, inject anything or send input to the game.

**It shows no game data.** Check the launch option from step 2, then restart Dota. The **Setup** button shows which step
is missing. Allow the app if Windows Firewall asks: it only listens on your own PC (`localhost:3000`).

**The overlay doesn't show.** Set Dota to Borderless Window, and check that the overlay is on in Settings.

**It doesn't start.** It needs Microsoft Edge WebView2, which is already on most Windows 10/11 PCs.

**Do I need an API key?** No. API keys are optional and only used for extra data collection.

**Where are my settings and history?** In the `data` folder next to the app. To update, unzip the new version and copy
your `data` folder across.

## For developers

```
rust-src/    the Windows app (Rust)
mom-html/    the advisor page (embedded in the exe) and the Dota config file
data/        event data, refreshed by a daily GitHub Action
cloud/       the replay reader that runs on GitHub Actions (results on the cloud-data branch)
docs/        the player guide that ships in the zip, and screenshots
tools/       the daily data update script
logo/        logo files
```

### Building from source

You need the **Rust GNU toolchain** ([rustup.rs](https://rustup.rs)) and **WinLibs GCC** ([winlibs.com](https://winlibs.com),
x86_64, POSIX threads), here unzipped to `%USERPROFILE%\winlibs`.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
cd rust-src
$env:PATH = "$env:USERPROFILE\winlibs\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "x86_64-w64-mingw32-gcc"
cargo build --release
strip -o "Midway of Madness Plus.exe" target\release\mom_advisor.exe
```

To run it, put the exe next to an `app\` folder holding the two files from `mom-html/` and a `data\` folder with the files
from `data/`. An `app\index.html` overrides the page embedded in the exe, so you can edit the page without rebuilding.

| Option | Effect |
|---|---|
| `--window-only` | advisor window without the overlay |
| `--overlay-only` | overlay without the advisor window |
| `--no-ocr` | don't read the shop from the screen |

## Credits

Event data from the [Midway of Madness wiki](https://midway-of-madness-wiki.pages.dev/); public match data from
[OpenDota](https://www.opendota.com). Not affiliated with or endorsed by Valve. Dota 2 is a trademark of Valve Corporation.

## License

[MIT](LICENSE). The vendored WebView2 loader binaries in `rust-src/vendor-wv` are Microsoft's and keep their own license.
