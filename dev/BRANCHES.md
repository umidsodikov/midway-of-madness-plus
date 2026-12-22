# How changes are made

`main` is always the version that is installed and released. Nothing is built for release from any other branch.

## One branch per change

| Branch | For |
| --- | --- |
| `feat/<name>` | one new feature |
| `fix/<name>` | one bug fix |

Start every branch from `main`, and keep it to one feature or fix:

    git switch main
    git switch -c feat/hero-pick-popup

## Before merging

1. `cargo build --release` and `cargo test --release` in `src/core` and `src/app` pass.
2. `node src/tests/e2e.mjs` passes: the whole program against screenshots.
3. A change to the overlay or a pop-up is checked in the real program with made-up game data.
   Never start a test copy while Dota 2 is running.

## Merging

Merge with a merge commit, so each change stays visible as one piece and can be undone as one piece:

    git switch main
    git merge --no-ff feat/hero-pick-popup

Merge tested branches one at a time. After the last one, run the checks again on `main`, because two changes that
work alone can still break each other. Then delete the merged branches (`git branch -d <name>`).

To undo a merged change: `git revert -m 1 <merge commit>`.

## Releasing

1. Set the new version in `src/app/Cargo.toml` on `main`.
2. Build and install from `main` only.
3. Pushing and publishing are done by hand by the maintainer, several changes at a time. Scripts and assistants
   commit locally and never push.

## Version numbers

Three numbers: overhaul, new feature, fix (2.1.1). See `src/CHANGELOG.md`.
