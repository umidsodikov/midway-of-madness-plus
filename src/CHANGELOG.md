# Versions

Three numbers, such as 2.1.1:

- first: a big overhaul
- second: something new or clearly better (the last number goes back to 0)
- third: fixes only

The number is set in `app/Cargo.toml` and nowhere else. Every build that gets installed has its own number and an entry here.

## 2.17.0 (2026-12-25)
- What to buy, late-game items, rewards and skills are learned only from runs on Puppet King and harder.

## 2.16.0 (2026-12-25)
- The window looks like Dota's own Midway screens. Contributed by lucasbenica. New pictures in the READMEs.

## 2.15.0 (2026-12-25)
- "Update now" downloads a new version, checks it and starts the app again with it. "Install updates by itself" in the settings does that alone while Dota is closed; it is off at first. Contributed by lucasbenica.

## 2.14.0 (2026-12-25)
- Runs on Clown (difficulty 1) no longer count in what the app suggests: many players only collect souvenirs there. "Late-game items that win" leaves them out too.

## 2.13.3 (2026-12-25)
- Souvenirs and antiques have the same count on Achievements and in the Collection: after a run, after a tick by hand, and after Dota's list was read.

## 2.13.2 (2026-12-24)
- Fixed: "Defeat Cogliacci on Puppet King or higher with every hero" and "Unlock every hero" could stay one short after you finished them.
- The list of "Unlock every hero" is read too, live and from a screenshot, and a list that is read completely counts at once.

## 2.13.1 (2026-12-24)
- Fixed for Dota in Portuguese: "Pedra do Abismo" at the top of the screen is no longer taken for the encore, and an extra life on offer is found.

## 2.13.0 (2026-12-24)
- New: the app speaks Brazilian Portuguese and reads Dota in it. Contributed by lucasbenica on GitHub.
- Fixed: with Dota in Spanish, "Stage 2: Finale" could be read as "Stage 1: Finale".

## 2.12.3 (2026-12-23)
- Fixed: with Dota in Chinese on a small screen (1366x768, 1280x720) the name of your hero was often not read, and then your souvenirs were not tracked.
- Fixed: "Stage 1: Finale" was sometimes read as the Grand Finale. The suggestions in that shop were then made for the last fight, and "Shop by shop" on the last run page showed "Grand Finale" for every later shop. Runs already saved are shown right too.
- The totals in "Shop by shop" are now the gold you spent, so the last one matches "gold spent in shops".

## 2.12.2 (2026-12-23)
- Fixed: souvenirs of teammates, and effects passing over the row, were sometimes counted as yours.

## 2.12.1 (2026-12-23)
- Achievements: the antiques are a line with the others again, without pictures, since the Collection shows them. Before Dota's list is read, the count is that of the Collection.
- Fixed: a hero that was once unticked by hand stayed unticked after a Puppet King win.

## 2.12.0 (2026-12-23)
- Point at any item, augment or souvenir to see what it does, in Dota's own words, with an augment's numbers for its tier. Price, wins and the other facts are below it.
- "Win points" are now said in plain words: how many more or fewer wins in 100 runs than with other items for the same gold.
- Late-game items that win: click an item to see how it is built, down to the smallest parts.
- Achievements: the antiques are shown as a list too, built and not built yet.
- Fixed: the antiques achievement was not copied when more were built than it asks for ("23 / 22").
- Fixed: the first list of achievements after a start could be missed until the mouse moved to another one.
- Fixed: a click on a team item after a run emptied the target build.
- Fixed: "My items" was empty after a run while its augments and souvenirs were still listed.

## 2.11.0 (2026-12-23)
- Achievements: "Add screenshot" reads a picture taken while a list is open (several at once, or Ctrl+V). It only adds to the collection, it never takes anything away.
- Achievements: each list says how much of it was read.
- Run page: without a game it shows the last run with the usual cards under it. In a game, from the hero pick on, only the cards of the run.
- Fixed: lists of achievements were often not copied, or missing souvenirs and heroes were taken for earned ones. They are now read on every screen shape, also when Dota's picture is smaller than its window.

## 2.10.1 (2026-12-23)
- Every souvenir you have is recorded, whether it came from a visitor, the shop or a prize: the app reads the row next to your gold. Before, only some of them were noticed.
- A souvenir counts for the collection after the first boss, as in the game.

## 2.10.0 (2026-12-23)
- The last run has a new look: your bag with the augments on each item in the colour of their rarity, souvenirs, augments and team side by side, and one timeline with gold, purchases and the public runs.

## 2.9.0 (2026-12-23)
- Suggestions for Keeno, Zappy, Smitty, Recycleseus, Ditto, Fortuna, Eggmund and Asmodeal's gold trade.
- A shop without anything to buy says so next to your gold.
- The last run shows the gold that went into augments, lives and re-rolls, and no longer calls a low item value a mistake.
- Fixed: a shop with four item columns had marks in the wrong place, or none at all. The marks also follow a column that is scrolled.
- Fixed: on ultrawide screens the pick screen shows only heroes you can still pick.
- Fixed: the Grand Finale was sometimes taken for the stage before it.

## 2.8.1 (2026-12-23)
- Fixed: on ultrawide screens (21:9, 32:9) the marks and pop-ups stood in the wrong place and the screen was read badly. They now follow Dota's own layout, also on 16:10 and when a 16:9 picture is stretched over the screen.

## 2.8.0 (2026-12-22)
- Hero and team shows what each teammate carries. "Team already has" has a button for each aura and team item: what is ticked is not suggested to you. Reading a teammate's items ticks them by itself.
- Fixed: when the app was started in the middle of a run, the first shop could show one plan and change it a moment later.

## 2.7.0 (2026-12-22)
- Collection: click an antique to see its bonuses and effects, or point at an antique or one of its parts.
- The app calls itself "the app" or "Midway of Madness Plus" in its texts.

## 2.6.0 (2026-12-22)
- Building has "More options" again: the other items to build, each with its parts.
- "Late-game items that win" is back: finished items on your hero with their win rate in public runs.

## 2.5.0 (2026-12-22)
- Last run: while nothing is running, the window shows how the last run went, with numbers, what went well, what went wrong and every shop.
- The app always aims for the win. The choice between win, antiques and souvenirs is gone. Something still missing in the collection, or a hero an achievement needs, is marked and goes first only when it is about as good.
- No free re-roll is suggested when too little gold is left to buy anything.
- With a souvenir that unlocks the ultimate at level 1, the ultimate is suggested first.
- Skills carry the names Dota shows; 13 were wrong.
- The stage is read more often, and a purchase in the last moment of a shop is counted.

## 2.4.0 (2026-12-22)
- The app speaks Russian, Spanish and Simplified Chinese: window, marks, pop-ups and tips, with Dota's own names for items, heroes, skills and souvenirs.
- It also reads the screen when Dota runs in one of these languages. Both languages are found automatically and can be set in Settings.
- A Chinese Dota is read with a larger picture, a second look at each shop column, and a second reader for the numbers.
- A price is found from the column's total also when both the price and its augment were misread.

## 2.3.0 (2026-12-22)
- My stats says what to expect: how often public runs are won on your difficulty, also with the best-rated choices.

## 2.2.0 (2026-12-22)
- Hero suggestions learn from whole teams that won and lost. It also says when a hero is weaker with a teammate.
- Item, souvenir and augment suggestions in the middle of a run learn from lost runs too.

## 2.1.1 (2026-12-22)
- Newest event data built in, clearer wording.

## 2.1.0 (2026-12-22)
- Better item suggestions in the middle of a run: the model now also learns from runs that ended early.
- Downloads a newer finished model by itself.

## 2.0.0 (2026-12-22)
- A new app, written from the beginning.
- The shop plan says when to buy or finish the item with the big icon at the top, and what is still missing.
- A build that fits the gold of a run, with extras listed apart.
- Augments go into a named item only when they make it clearly stronger.
- Each achievement is listed once. Marks disappear at once when the shop closes.
