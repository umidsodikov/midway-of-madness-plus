<p align="center"><img src="logo/logo_128.png" alt="Midway of Madness Plus logo" width="96"></p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a></p>

# Midway of Madness Plus

A live helper for the Dota 2 **Midway of Madness** event. It follows your run and tells you which hero to pick, what to
buy in each shop and in which order, which reward to take and which skill to learn. The app draws it right on the game.

**[Download the latest release](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest)**, unzip it and open
`Midway of Madness Plus v2.exe`. Windows 10/11, nothing to install.

![Purchases marked in order on Dota's own shop](docs/screenshots/shop-marks.png)

## Features

### In the shop
The purchases are numbered on Dota's own shop: **BUY 1, 2, 3**, in the order that fits your gold. The marks are only a
picture: clicks go through to the game, and they disappear as soon as the shop closes.

- **Whole items**: when the big icon at the top is the thing to click, the mark is on that icon. **FINISH** means you
  already have the parts.
- **PIN** a column you want later, and **RE-ROLL** when nothing left here helps your build.
- **Augments** are suggested only when they are worth their gold, with the item to put them in when it matters.
- **No guessing**: a price that can't be read for certain gets a **?** and not a wrong tip.

<img src="docs/screenshots/buy-next.png" alt="The same plan in the window, with what is still missing" width="560">

### A build you can finish
A target build for your hero that fits the gold of a run, how far each item is, and which part comes next. Items for
leftover gold are listed apart.

**More options** opens the other items to build, each with its parts. **Late-game items that win** shows how often public runs
with a finished item were won on your hero. Costly items look better there, because won runs last longer.

Click a late-game item to see how it is built. Point at any item, augment or souvenir to see what it does.

<img src="docs/screenshots/target-build.png" alt="Target build, the item being built, extras and late-game items" width="480">
<img src="docs/screenshots/more-options.png" alt="More options, each item with its parts" width="480">
<img src="docs/screenshots/late-game-items.png" alt="A late-game item with what it does and how it is built" width="640">

### Hero pick
The best heroes for the team you have, with the reason, on the pick screen and in the window. It knows which heroes win
and lose together. Heroes you still need for the achievement move up.

<img src="docs/screenshots/hero-popup.png" alt="Three best heroes on the pick screen" width="700">
<img src="docs/screenshots/pick-a-hero.png" alt="The longer hero list in the window" width="700">

### Rewards
What to take from Crumpy, the clowns and other visitors such as Smitty, Ditto or Eggmund.

<img src="docs/screenshots/reward-popup.png" alt="The best reward is marked" width="700">

### Skills, hero tips and the next boss
A small pop-up when a skill point is free, the order for the next levels, and what helps in the next boss round.

<img src="docs/screenshots/skill-popup.png" alt="Skill pop-up next to the hero" width="700">
<img src="docs/screenshots/skills-and-boss.png" alt="Hero tips, skill order and next boss" width="460">

### Your team
What the team is good at and what it lacks. Click a teammate in the game and their items
show up here. **Team already has** ticks auras and team items by itself, and you can tick them by hand too. What is
ticked is not suggested to you.

<img src="docs/screenshots/team.png" alt="Teammates' items, what the team already has and team strengths" width="560">

### Everything in one window
For a second monitor. There is also a compact window with only the next purchase, skill and reward, and a big overlay for
playing on one screen.

<img src="docs/screenshots/main-window.png" alt="The window during a run" width="800">
<img src="docs/screenshots/compact-window.png" alt="The compact window" width="320">

### Collection and achievements
Antiques and souvenirs are ticked when you get them. Click an antique for its bonuses, recipe and the heroes it suits. Point at an
achievement in Dota and your progress is copied, or add a screenshot of it with **Add screenshot**. The app always aims for the win: something you still miss goes first only
when it is about as good. **My stats** shows your own past runs, only to you.

<img src="docs/screenshots/collection.png" alt="Antiques and souvenirs" width="700">
<img src="docs/screenshots/achievements.png" alt="Achievement progress" width="700">

### Last run
While no run is going, the window shows how the last one went: length, deaths, gold, what went well, what went wrong and
every shop. Your item value is compared with public runs of the same difficulty.

<img src="docs/screenshots/last-run.png" alt="The last run" width="800">

### Languages
The app speaks English, Russian, Spanish, Brazilian Portuguese and Simplified Chinese, with Dota's own names. The language is taken from Dota and
can be changed under **Settings > Language**.

The app reads Dota's texts from the screen, so Dota's own language matters too:

| Dota's language | Reading the screen |
|---|---|
| English | tested on screenshots from real runs |
| Russian, Spanish, Brazilian Portuguese | new: tested only on screenshots with the English words replaced by Dota's own, not yet in a real run |
| Simplified Chinese | new: tested the same way, not yet in a real run. A **?** instead of a price shows up a little more often |

**Playing Dota in Russian or Chinese?** The app needs Windows' text recognition for that language. A Windows in the same
language usually has it. Otherwise open the Windows settings, **Time & language > Language & region** (**Language** in
Windows 10), choose **Add a language** and add **Russian** or **Chinese (Simplified, China)**. You don't have to change the
language of Windows. The app says when it is missing and has a button to these settings.

If something is read wrong, please [report it](https://github.com/umidsodikov/midway-of-madness-plus/issues) with a screenshot.
Until then you can play Dota in English and keep the app in your language.

### Settings
Every feature has its own switch.

<img src="docs/screenshots/settings.png" alt="Settings" width="800">

### Learns from real runs
Items, souvenirs, augments, heroes and whole teams are ranked with hundreds of thousands of public event runs, won and lost,
with harder runs counting more. Most of these runs come from
[DC Build Brain](https://github.com/madonchik123/dc-build-brain), which reads public replays and shares the results. The
app downloads newer results by itself.

**No guide wins every run.** Midway of Madness Plus follows what won most often in public runs. This is how often players won there.
They were not using this app, and good players may also choose better, so it shows what to expect and is not a promise.

| Difficulty | All runs won | Won, of players who reached the final boss | Same, with the best-rated choices |
|---|---|---|---|
| Clown | 76% | 85% | 95% |
| Joker | 69% | 82% | 93% |
| Jester | 43% | 62% | 79% |
| Harlequin | 21% | 43% | 60% |
| Puppet King | 35% | 57% | 74% |
| Insanity (6) | 21% | 40% | 59% |
| Level 7 | 20% | 37% | 52% |
| Level 8 and up | 28% | 46% | 65% |

"Best-rated choices" are the 20% of players whose items, souvenirs and augments the model rates highest, compared with
players of the same hero, difficulty and similar gold. Measured on runs the model had not learned from.

## What it doesn't do

Dota doesn't give apps your event progress, so the app can't load all of it by itself:

- **Achievements don't sync on their own.** Open the event's Achievements screen in Dota and point at an achievement: the app copies
  the progress from its tooltip. A screenshot taken while the list is open works too. Do it again to update it.
- **Your collection isn't loaded at the first start.** Point at the antique and souvenir achievements to copy what you already have,
  or click antiques and souvenirs in the app to tick them.
- **Runs from before you used the app are missing.** **My stats** shows only runs the app was open for.
- **New antiques and souvenirs are tracked only while the app is running.** A souvenir counts once the first boss is beaten.
- **It can miss something**, because achievements and souvenirs are read from the screen. Two pairs of souvenirs also look exactly
  the same, so now and then you may have to tick one yourself.

## Setup

1. Download the zip from [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest) and unzip it.
2. Open **`Midway of Madness Plus v2.exe`**. The Setup window shows what is missing, with a button next to each point.
3. Dota needs a launch option, or it sends no game data. In Steam: **Library** > right-click **Dota 2** >
   **Properties** > **Launch Options**, and add `-gamestateintegration`. Then restart Dota.
4. In Dota's video settings choose **Borderless Window**, so the marks can show on top.

Then just play. Your hero and your run are found by themselves.

**Coming from an older version?** Put the unzipped `v2` folder inside the old program's folder before the first start.
Your collection, achievements and past runs are copied over, and the old files stay as they are. Close the old program
first: with both open, the marks show twice.

| Key | Effect |
|---|---|
| Ctrl+Alt+M | marks on or off |
| Ctrl+Alt+K | big overlay on or off |
| Ctrl+Alt+J | read the shop again |

You can change the keys in Settings. If another program already uses one, the window says so.

## Linux

New, and not yet tried in a real run: it was tested on X11, GNOME, KDE Plasma and sway with screenshots of real shops.
Please [report](https://github.com/umidsodikov/midway-of-madness-plus/issues) what works and what doesn't.

1. Download the `linux` archive from [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest), unpack it, and start `./midway-of-madness-plus` in a terminal.
   `./add-to-menu.sh` adds it to your program menu.
2. In Steam, set Dota's launch options to `SDL_VIDEO_DRIVER=x11 %command% -gamestateintegration`. On Wayland desktops the marks can't be drawn on Dota without the first part.
3. Click **Set up** next to Dota's file in the Setup window, start Dota again and choose **Borderless Window** in its video settings.

The window opens in Chrome, Chromium, Brave, Vivaldi or Edge without tabs, or else in your usual browser. On a Steam Deck it works
only in Desktop Mode. Reading Dota in Russian or Chinese needs no extra download here.

## FAQ

**Is it safe to use?** It uses only what Dota sends through Valve's official Game State Integration and what is visible on
your screen. It does not read the game's memory, inject anything, or click or type for you.

**It shows no game data.** Check the launch option from step 3 and restart Dota. **Settings > Check the setup** shows
which step is missing. The app only listens on your own PC (`localhost:3040`).

**The marks don't show.** Set Dota to Borderless Window and check **Marks on Dota's shop** in Settings.

**It doesn't start.** It needs Microsoft Edge WebView2, which is already on most Windows 10/11 PCs.

**Windows warns about an unknown publisher.** The program is not signed. The full source code is here if you prefer to
build it yourself.

**Where is my data?** In the `data` folder next to the program. To update, replace the program and keep that folder.

## For developers

```
src/core/    the decisions: shop reading, build, plan (Rust, no Windows code) and its tests
src/app/     the program: screen, marks, window, setup (Linux parts in src/app/src/linux)
src/ui/      the page shown in the window
src/tests/   the whole program against screenshots
cloud/       the replay reader that runs on GitHub Actions
data/        event data, refreshed every day
dev/         how the app is built, model training, checks
docs/        player guide (README.txt in the zip) and screenshots
tools/       the daily data update
logo/        logo files
```

[How the app is built](dev/DESIGN.md) explains the parts.

To build it you need the **Rust GNU toolchain** ([rustup.rs](https://rustup.rs)) and **WinLibs GCC**
([winlibs.com](https://winlibs.com), x86_64, POSIX threads), here unzipped to `%USERPROFILE%\winlibs`.

```powershell
rustup default stable-x86_64-pc-windows-gnu
$env:PATH = "$env:USERPROFILE\winlibs\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "x86_64-w64-mingw32-gcc"
cd src\core; cargo test --release
cd ..\app; cargo build --release
```

The program is `target\release\mom_plus.exe`. It is one file and runs on its own.

On Linux: `cd src/app && cargo build --release`, with only Rust and a C compiler installed.

## Support

The app is free. If you want to support, you can do it using the button or by scanning the code.

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/A3V32CX8CF)

<a href="https://ko-fi.com/A3V32CX8CF"><img src="docs/support-qr.png" alt="QR code that opens the Ko-fi page" width="160"></a>

## Credits

- **[DC Build Brain](https://github.com/madonchik123/dc-build-brain)** by madonchik123: the main source of the run data
  the app learns from. Thank you for sharing it.
- [OpenDota](https://www.opendota.com): public match data.
- [Midway of Madness wiki](https://midway-of-madness-wiki.pages.dev/): items, souvenirs, augments and pictures.

Not affiliated with or endorsed by Valve. Dota 2 is a trademark of Valve Corporation.

## License

[MIT](LICENSE). The WebView2 loader files in `src/vendor-wv` are Microsoft's and keep their own license.
