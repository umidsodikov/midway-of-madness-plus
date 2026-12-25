# How the app is built

Goal: an app that decides reliably and can be tested without a game. Everything that decides something lives in one library; the program around it
only reads the screen and draws.

```
 Dota GSI ─┐                      ┌─> marks on Dota's shop   (native, click-through)
 screen ───┤  app  ──events──> core ──view──> pop-ups        (native)
 files ────┘                      └─> main window            (page, only draws the view)
```

## Parts
- `src/core`: Rust library, no Windows code. `Engine` takes events (`game state`, `screen read`, `shop closed`, `click`, `setting`) with a time
  and returns a `View`. Same events in, same view out: tests and recorded games use exactly the code the player uses.
- `src/app`: the Windows program: capture, text reading, shop watch, windows, tray, hotkeys, local server, data jobs, import from older versions.
- Linux: `src/app/src/linux` holds the parts that differ (`capture`, `overlay`, `letters`, `ocr` + `nn`, `window`, `sys`, `standin`); `main.rs` picks the files, everything
  else is shared. Marks, hotkeys and the picture of Dota go through X11, on Wayland through XWayland, so Dota has to run there too (`sys::option`). Text is read by
  PaddleOCR networks inside the program (`res/linux`, see its `NOTICE.md`). The page opens in a browser window.
- `src/ui`: one page (html, css, js) that draws the `View`. No decisions, no storage.
- `dev/model`: model training. `src/core/examples`: `replay` (recorded games), `follow` (made-up runs that follow the app), `readcheck`, `shots`, `sample`.
- `src/tests/e2e.mjs`: the whole program against screenshots shown full screen by a stand-in for the game (`--show`).
`cloud/` and `data/` are also used by older versions of the app and keep their format.

## Languages
- The core works in English. `tongue.rs` puts every line read from a Russian, Spanish, Portuguese or Chinese Dota into Dota's English words right after the text reading,
  so shop, rewards and achievements have one code path. An English Dota skips it.
- `src/core/data/words.json` holds Dota's own words. After a Dota update that adds or renames something: `node tools/update-words.mjs "<dota 2 beta folder>"`.
- `src/core/data/phrases.json` holds the app's own texts. A new text needs all four translations; `tests/words.rs` fails without them.
- The data files have English or European words for some Brazilian names. `words.json` holds Dota's own under `pt`, and the screen reader knows both and English.
- In Russian the items, souvenirs and skills keep English names, so a second reader for Latin letters runs next to the Russian one.
- Chinese needs more: a picture about 3000 pixels wide, a separate look at each part of the shop (`PARTS` in `ocr.rs`), and the Latin reader for all numbers.
  Windows still leaves out some short words. A missing item name is found from its picture (`BLANK` in `tongue.rs`), a missing rarity from the augment's numbers.
- `README.*.md` and `docs/USER_GUIDE.*.txt` are translations of the English files: change all five together.

## State
- `Run` (one match: hero, difficulty, round, build, souvenirs, augments, team) and `Shop` (the open shop: columns, augments, offer, plan) are the
  only live state, saved as `data/run.json` after every change, so a restart mid-run continues. `Profile` (settings, collection, achievements,
  past runs) is `data/profile.json`.

## Shop
- A column = title, TOTAL, parts (price, owned, augment), recipe price, pinned. TOTAL is what a click on the top icon costs now.
- A column is trusted when its parts belong to the title's recipe and the open prices add up to TOTAL. One wrong number is repaired from the others;
  otherwise two equal reads in a row are needed. Until then the card shows "?" and is never a BUY.
- The plan is made once per shop from trusted cards and then kept. Reasons to touch it: reroll, new shop, a corrected price, a different purchase.
  A new column gets steps after the existing ones.
- Plan steps are only: buy item (top icon), buy part, finish item (recipe/top icon), buy augment, souvenir, life, pin column, reroll. The planner walks the
  steps with the gold before it returns them.

- Price rule: list price x one shop factor (about 0.9 to 1.1) + the augment premium by rarity. It is used to tell a misread price from a real one.
- The first two re-rolls of a shop are free and pinned columns stay, so an empty shop ends with a re-roll, not with "save". Below 450 gold there is no re-roll: nothing it brings could be bought.
- A re-roll is noticed by new titles, or by the re-roll button moving on while a column is gone (two looks in a row).

## Build
- Budget: item gold a run really has per round and difficulty (public event runs, low quartile). Build = the set of big items with the best
  model value that fits, one pair of boots, no double jobs, no aura the team has; fillers for the other slots; extras listed apart.
- The app always aims for the win. Something the collection or an achievement still needs gets one point, so it only breaks near ties.
- Kept for the run. Swapped only when another choice is better by a named margin, or the item can't be finished any more.

## Model
- Points per hero and choice are trained on public runs that reached the final boss (wins and losses, hard runs weighted up); see `src/core/data/win_model.json`. Only runs on difficulty 5 and up teach anything
  (`dev/model/min-diff.mjs`); easier levels use what was learned there. Runs on 2 to 4 are only counted for the win rates shown as "what to expect". The model file
  has the limit in `min_diff`, and the app refuses a file with a lower one than its own.
  `economy.json`, `offers.json`, `rewards.json`, `skills.json` come from the same runs. Hand-set numbers are in `core/src/tune.rs`,
  each with its reason.

## Speed
- Shop open/closed: a small strip of the panel is compared every 25 ms, separate from text reading. Closed = marks and pop-ups hidden in the same step.

## Living next to an older version
- Own port (3040), GSI file, window class, single-instance name, browser profile, hotkeys and data folder. Imports a copy of the old data once.
