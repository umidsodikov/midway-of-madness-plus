// The easiest difficulty the training learns from: 5 (Puppet King). Easier runs teach nothing: many are won with any choice, and on 1 (Clown) people farm souvenirs.
export const MIN_DIFF = 5, counts = d => d >= MIN_DIFF;
// Runs from this difficulty up are still counted for the win rates the app shows as "what to expect". The model is only tested on them, it never learns from them.
export const SHOWN_DIFF = 2, shown = d => d >= SHOWN_DIFF;
