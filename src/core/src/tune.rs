//! Every number that was chosen by hand, with its reason. Learned numbers live in core/data.
//! "Points" are win points in percent: +1 means one more win in 100 runs, at equal wealth.

/// prices: what an augment adds to an item's price, by rarity (read from shop screenshots: item price minus the plain price)
pub const AUG_PREMIUM: [i32; 5] = [0, 250, 500, 800, 1200];
/// items below this list price are parts or fillers, never a build target
pub const BIG: i32 = 2000;
/// an item with this much of its cost already in the bag counts as started
pub const STARTED: f64 = 0.30;
/// at most this many big items besides boots; the budget usually allows 3 or 4
pub const MAX_BIG: usize = 5;
/// part of the gold in hand that ends up in items; the rest goes to re-rolls, augments and lives (84% in 49 recorded runs)
pub const GOLD_TO_ITEMS: f64 = 0.84;
/// a new build choice must be this many points better before the shown build changes, so it stays put for the run
pub const SWITCH_POINTS: f64 = 4.0;
/// extra points for an item that is half paid or more, less below that: finishing beats starting something new
pub const STARTED_POINTS: f64 = 5.0;
/// one pair of boots belongs in every build: the end-of-run data can't show what walking faster is worth on the way there
pub const BOOTS_POINTS: f64 = 8.0;
/// Aghanim's Shard, once per run; public runs don't list it, so this is set to about the same rate as a good augment
pub const SHARD_POINTS: f64 = 2.5;
/// chance that an item still shows up must be at least this, unless it is on offer, pinned or started
pub const MIN_CHANCE: f64 = 0.45;
/// an item added to a build that is already under way must be this likely
pub const ADD_CHANCE: f64 = 0.80;
/// a finished item does more than its parts for the same gold; the model can't see unfinished plans, so finishing gets a small bonus
pub const FINISH_POINTS: f64 = 1.0;
/// the app always aims for the win. Something the collection or an achievement still needs goes first only when it is about as good
pub const STILL_NEEDED: f64 = 1.0;
/// any augment in a free socket, before its own points: slope of the model's "number of augments" groups (4 to 16 augments)
pub const AUGMENT_POINTS: f64 = 1.3;
/// any souvenir, before its own points: slope of the model's "number of souvenirs" groups (2 to 6), halved because runs that last longer hold more
pub const SOUVENIR_POINTS: f64 = 3.0;
/// extra points by augment rarity against common (wins at equal difficulty)
pub const TIER_POINTS: [f64; 5] = [0.0, 0.0, 0.9, 1.4, 1.8];
/// an augment with an Eldritch weakness
pub const PENALTY_POINTS: f64 = -0.8;
/// gold is worth this much elsewhere (points per 1,000): a buy outside the build has to beat it
pub const GOLD_BAR: f64 = 1.7;
/// in the last shops gold has no other use, so nearly anything that helps is worth it
pub const LAST_BAR: f64 = 0.3;
/// one more life when few are left; measured differences are about three times larger, but strong teams also keep more lives
pub const LIFE_POINTS: [f64; 5] = [4.0, 3.5, 2.0, 0.8, 0.0];
/// an item is named for an augment only when it gains this much more than the next one
pub const NAMED_ITEM_LEAD: f64 = 1.25;
/// a paid re-roll may cost at most this share of the gold in hand
pub const REROLL_SHARE: f64 = 0.16;
/// gold that must be left after a re-roll for it to make sense (the cheapest useful parts)
pub const REROLL_KEEP: i32 = 600;
/// a free re-roll helps only when this much gold is left for what it brings (the cheapest parts, a life)
pub const FREE_REROLL_KEEP: i32 = 450;
/// the list of late items: share of the hero's runs (%) an item needs so that its win rate means something, and how many are shown
pub const LATE_SHARE: f64 = 3.0;
pub const LATE_SHOWN: usize = 12;
/// other items under "More options"
pub const MORE_OPTIONS: usize = 6;
/// the look back at a run: points from which an item counts as strong, a weak choice, and gold that lay idle
pub const RECAP_STRONG: f64 = 5.0;
pub const RECAP_WEAK: f64 = 1.5;
pub const RECAP_IDLE: i32 = 1500;
/// a teammate's strength gap or missing role moves a hero pick by about this much
pub const GAP_POINTS: f64 = 1.5;
/// an item that hardly anyone on this hero finishes loses up to this many points: the model has little to go on there
pub const UNUSUAL_POINTS: f64 = 3.0;
/// an item needs more than this to be worth a slot in the build; gold does as much elsewhere otherwise
pub const WORTH_A_SLOT: f64 = 1.5;
