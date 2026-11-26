//! Layout scoring and the permutation evaluator used by generation.

use rand::seq::SliceRandom;
use rand::Rng;

use crate::analysis::apostrophe::ApostropheTerm;
use crate::config::BalanceSource;
use crate::corpus::{Corpus, SPACE_INDEX};
use crate::model::geometry::{finger_hand, finger_kind, key_index, KEYS, NF, NK};
use crate::model::Model;
use crate::scoring::scorer::{tri_idx, tri_idx_u8, Tables, SPACE_ID};

pub const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
pub const FORDER: [char; 4] = ['P', 'R', 'M', 'I'];
pub const N_LETTERS: usize = 26;
pub const N_ITEMS: usize = NK;
const BALANCE_FLOOR_SHARE: f64 = 0.5;
const BALANCE_GUARD_WEIGHT: f64 = 10.0;

pub type Usage = [[f64; 4]; 2];

pub fn keymap(layout: &str) -> Vec<(char, usize)> {
    let chars: Vec<char> = layout.chars().collect();
    let mut out = Vec::new();
    for (i, ch) in chars.iter().enumerate() {
        if ch.is_ascii_alphabetic() && i < NK {
            if let Some(k) = key_index(KEYS[i]) {
                out.push((*ch, k));
            }
        }
    }
    out
}

pub fn remap_for_layout(layout: &str) -> [i32; 27] {
    let mut remap = [-1i32; 27];
    for (ch, key) in keymap(layout) {
        if ch.is_ascii_lowercase() {
            remap[(ch as u8 - b'a') as usize] = key as i32;
        }
    }
    remap[SPACE_INDEX] = SPACE_ID as i32;
    remap
}

/// Resolve a corpus n-gram ID against an item-key array.  Corpus IDs `0..26`
/// are letters and `SPACE_INDEX` is the implicit space key, which is not one of
/// the 30 physical layout slots.
#[inline]
pub fn corpus_key(kid: &[u8], id: usize) -> u8 {
    if id == SPACE_INDEX {
        SPACE_ID as u8
    } else {
        kid[id]
    }
}

/// Accumulate one encoded trigger finger into a balance usage table.  Space
/// uses the dedicated thumb sentinel, which is outside the four per-hand
/// finger kinds tracked by the balance objective.
#[inline]
pub fn add_finger_usage(usage: &mut Usage, finger: u8, delta: f64) {
    let finger = finger as usize;
    if finger < NF {
        usage[finger_hand(finger)][finger_kind(finger)] += delta;
    }
}

pub fn score_layout(layout: &str, corpus: &Corpus, tables: &Tables) -> f64 {
    let remap = remap_for_layout(layout);
    let mut total = 0.0;
    let mut weighted = 0.0;
    for (ids, &count) in corpus.tri_ids.iter().zip(corpus.tri_counts.iter()) {
        let a = remap[ids[0]];
        let b = remap[ids[1]];
        let c = remap[ids[2]];
        if a < 0 || b < 0 || c < 0 {
            continue;
        }
        total += count;
        let idx = tri_idx(a as usize, b as usize, c as usize);
        weighted += tables.tri[idx] * count;
    }
    if total == 0.0 {
        0.0
    } else {
        weighted / total
    }
}

pub struct Evaluator<'a> {
    pub corpus: &'a Corpus,
    pub tables: &'a Tables,
    pub model: &'a Model,
    pub punctuation: Vec<char>,
    pub slots: Vec<usize>,
    pub slot_key: Vec<u8>,
    pub default_finger: Vec<usize>,
    pub hand: Vec<usize>,
    pub lfreq: Vec<f64>,
    pub tri_idx_slot: Vec<[u8; 3]>,
    pub tri_counts: Vec<f64>,
    pub inc: Vec<Vec<u32>>,
    pub n_tri: f64,
    pub w_balance: f64,
    pub w_hand: f64,
    pub flat_share: [f64; 4],
    pub balance_source: BalanceSource,
    pub hand_restrictions: [Option<usize>; 26],
    pub apostrophe: Option<ApostropheTerm>,
}

impl<'a> Evaluator<'a> {
    pub fn new(
        corpus: &'a Corpus,
        tables: &'a Tables,
        model: &'a Model,
        punctuation: &[char],
        flat_share: [f64; 4],
        w_balance: f64,
        w_hand: f64,
    ) -> Result<Self, String> {
        if punctuation.len() != N_ITEMS - N_LETTERS {
            return Err(format!(
                "need {} punctuation characters, got {}",
                N_ITEMS - N_LETTERS,
                punctuation.len()
            ));
        }
        let slots: Vec<usize> = (0..N_ITEMS).collect();
        let slot_key: Vec<u8> = slots.iter().map(|&slot| slot as u8).collect();
        let default_finger: Vec<usize> = (0..N_ITEMS).map(|i| model.default_finger[i]).collect();
        let hand: Vec<usize> = (0..N_ITEMS)
            .map(|i| crate::model::geometry::hand_of(KEYS[i]))
            .collect();
        let mut lfreq = vec![0.0; 26];
        for (i, ch) in LETTERS.chars().enumerate() {
            lfreq[i] = *corpus.letters.get(&ch).unwrap_or(&0.0);
        }
        let sum: f64 = lfreq.iter().sum();
        if sum > 0.0 {
            for v in &mut lfreq {
                *v /= sum;
            }
        }
        let mut tri_idx_slot = Vec::new();
        let mut tri_counts = Vec::new();
        let mut inc: Vec<Vec<u32>> = vec![Vec::new(); N_ITEMS];
        for (ids, &count) in corpus.tri_ids.iter().zip(corpus.tri_counts.iter()) {
            if ids.iter().all(|&c| c <= SPACE_INDEX) {
                let k = tri_idx_slot.len() as u32;
                tri_idx_slot.push([ids[0] as u8, ids[1] as u8, ids[2] as u8]);
                tri_counts.push(count);
                for &id in ids {
                    inc[id].push(k);
                }
            }
        }
        let n_tri = tri_counts.iter().sum::<f64>();
        Ok(Self {
            corpus,
            tables,
            model,
            punctuation: punctuation.to_vec(),
            slots,
            slot_key,
            default_finger,
            hand,
            lfreq,
            tri_idx_slot,
            tri_counts,
            inc,
            n_tri: if n_tri == 0.0 { 1.0 } else { n_tri },
            w_balance,
            w_hand,
            flat_share,
            balance_source: BalanceSource::Chosen,
            hand_restrictions: [None; 26],
            apostrophe: None,
        })
    }

    pub fn set_hand_restrictions(&mut self, restrictions: [Option<usize>; 26]) {
        self.hand_restrictions = restrictions;
    }

    pub fn set_balance_source(&mut self, source: BalanceSource) {
        self.balance_source = source;
    }

    pub fn set_apostrophe(&mut self, term: ApostropheTerm) {
        self.apostrophe = Some(term);
    }

    #[inline]
    fn slot_hand_allowed(&self, letter: usize, slot: usize) -> bool {
        self.hand_restrictions[letter].is_none_or(|hand| self.hand[slot] == hand)
    }

    #[inline]
    fn item_hand_allowed(&self, item: usize, slot: usize) -> bool {
        item >= N_LETTERS || self.slot_hand_allowed(item, slot)
    }

    pub fn perm_allowed(&self, perm: &[usize]) -> bool {
        (0..N_ITEMS).all(|item| self.item_hand_allowed(item, perm[item]))
    }

    pub fn swap_allowed(&self, perm: &[usize], a: usize, b: usize) -> bool {
        self.item_hand_allowed(a, perm[b]) && self.item_hand_allowed(b, perm[a])
    }

    pub fn cycle3_allowed(&self, perm: &[usize], a: usize, b: usize, c: usize) -> bool {
        self.item_hand_allowed(a, perm[b])
            && self.item_hand_allowed(b, perm[c])
            && self.item_hand_allowed(c, perm[a])
    }

    pub fn constrained_shuffle(&self, rng: &mut impl Rng) -> Result<Vec<usize>, String> {
        let mut slots_by_hand: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for slot in 0..N_ITEMS {
            slots_by_hand[self.hand[slot]].push(slot);
        }
        let mut letters_by_hand: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        let mut free = Vec::new();
        for letter in 0..N_LETTERS {
            match self.hand_restrictions[letter] {
                Some(hand) => letters_by_hand[hand].push(letter),
                None => free.push(letter),
            }
        }
        for item in N_LETTERS..N_ITEMS {
            free.push(item);
        }
        let mut perm = vec![usize::MAX; N_ITEMS];
        let mut used = [false; N_ITEMS];
        for hand in 0..2 {
            if letters_by_hand[hand].len() > slots_by_hand[hand].len() {
                return Err(format!(
                    "hand restrictions require {} letters on the {} hand, but only {} letter keys are available",
                    letters_by_hand[hand].len(),
                    if hand == 0 { "left" } else { "right" },
                    slots_by_hand[hand].len()
                ));
            }
            slots_by_hand[hand].shuffle(rng);
            for (i, &letter) in letters_by_hand[hand].iter().enumerate() {
                let slot = slots_by_hand[hand][i];
                perm[letter] = slot;
                used[slot] = true;
            }
        }
        let mut remaining: Vec<usize> = (0..N_ITEMS).filter(|slot| !used[*slot]).collect();
        remaining.shuffle(rng);
        free.shuffle(rng);
        for (item, slot) in free.into_iter().zip(remaining) {
            perm[item] = slot;
        }
        if perm.contains(&usize::MAX) {
            return Err("could not assign every item to a slot".to_string());
        }
        Ok(perm)
    }

    pub fn perturb(&self, perm: &[usize], rng: &mut impl Rng, k: usize) -> Vec<usize> {
        let mut cand = perm.to_vec();
        let mut idx: Vec<usize> = (0..N_ITEMS).collect();
        idx.shuffle(rng);
        let moved = &idx[..(2 * k).min(idx.len())];
        let mut a = 0;
        while a + 1 < moved.len() {
            let i = moved[a];
            let j = moved[a + 1];
            if self.swap_allowed(&cand, i, j) {
                cand.swap(i, j);
            }
            a += 2;
        }
        cand
    }

    pub fn key_ids(&self, perm: &[usize]) -> [u8; N_ITEMS] {
        let mut kid = [0u8; N_ITEMS];
        for (li, &slot) in perm.iter().enumerate() {
            kid[li] = self.slot_key[slot];
        }
        kid
    }

    pub fn weighted(&self, perm: &[usize]) -> f64 {
        let kid = self.key_ids(perm);
        let mut weighted = 0.0;
        for (ids, &count) in self.tri_idx_slot.iter().zip(self.tri_counts.iter()) {
            let idx = tri_idx_u8(
                corpus_key(&kid, ids[0] as usize),
                corpus_key(&kid, ids[1] as usize),
                corpus_key(&kid, ids[2] as usize),
            );
            weighted += self.tables.tri[idx] * count;
        }
        weighted
    }

    pub(crate) fn default_usage(&self, perm: &[usize]) -> Usage {
        let mut usage = [[0.0f64; 4]; 2];
        for li in 0..N_LETTERS {
            let slot = perm[li];
            let finger = self.default_finger[slot];
            usage[finger_hand(finger)][finger_kind(finger)] += self.lfreq[li];
        }
        usage
    }

    pub fn usage_from_kid(&self, kid: &[u8; N_ITEMS]) -> Usage {
        let mut usage = [[0.0f64; 4]; 2];
        for (ids, &count) in self.tri_idx_slot.iter().zip(self.tri_counts.iter()) {
            let idx = tri_idx_u8(
                corpus_key(kid, ids[0] as usize),
                corpus_key(kid, ids[1] as usize),
                corpus_key(kid, ids[2] as usize),
            );
            for &finger in &self.tables.tri_f[idx] {
                add_finger_usage(&mut usage, finger, count);
            }
        }
        usage
    }

    pub fn usage_from_perm(&self, perm: &[usize]) -> Usage {
        self.usage_from_kid(&self.key_ids(perm))
    }

    pub fn penalty_from_usage(&self, usage: &Usage) -> f64 {
        let mut pen = 0.0;
        for h in 0..2 {
            let total: f64 = usage[h].iter().sum();
            if total <= 0.0 {
                continue;
            }
            for fi in 0..4 {
                let share = usage[h][fi] / total;
                pen += ((share - self.flat_share[fi]) / self.flat_share[fi]).powi(2);
            }
        }
        pen *= self.w_balance;
        let hl = usage[0].iter().sum::<f64>();
        let hr = usage[1].iter().sum::<f64>();
        pen += ((hl - hr) / (hl + hr).max(1e-9)).powi(2) * self.w_hand;
        if self.w_balance > 0.0 {
            pen += balance_guard_penalty(usage, &self.flat_share);
        }
        pen
    }

    pub fn penalty(&self, perm: &[usize]) -> f64 {
        let usage = match self.balance_source {
            BalanceSource::Default => self.default_usage(perm),
            BalanceSource::Chosen => self.usage_from_perm(perm),
        };
        self.penalty_from_usage(&usage)
    }

    pub fn score(&self, perm: &[usize]) -> f64 {
        self.weighted(perm) / self.n_tri
            + self.penalty(perm)
            + self
                .apostrophe
                .as_ref()
                .map(|term| term.cost(perm, self.tables))
                .unwrap_or(0.0)
    }

    pub fn layout_str(&self, perm: &[usize]) -> String {
        let mut arr = vec![' '; N_ITEMS];
        for (li, &pos) in perm.iter().take(N_LETTERS).enumerate() {
            arr[pos] = LETTERS.as_bytes()[li] as char;
        }
        for (pi, &ch) in self.punctuation.iter().enumerate() {
            arr[perm[N_LETTERS + pi]] = ch;
        }
        arr.into_iter().collect()
    }
}

/// Put the four punctuation items on the punctuation slots in canonical
/// left-to-right order. Letter placement and the score are unchanged.
pub fn canonical_punctuation(perm: &mut [usize]) {
    let mut slots: Vec<usize> = perm[N_LETTERS..].to_vec();
    slots.sort_unstable();
    for (item, slot) in (N_LETTERS..N_ITEMS).zip(slots) {
        perm[item] = slot;
    }
}

/// Item-to-slot permutation in layout order.  Items 0..26 are letters a-z and
/// items 26..30 are punctuation positions.  Punctuation characters are matched
/// to their configured item when possible; unknown punctuation is assigned to
/// the remaining items in order of appearance.  This lets a layout string
/// round-trip through `layout_str` even when punctuation has been permuted.
pub fn perm_of(layout: &str, punctuation: &[char]) -> Result<Vec<usize>, String> {
    let chars: Vec<char> = layout.chars().collect();
    if chars.len() != N_ITEMS {
        return Err(format!(
            "layout must be {} characters, got {}",
            N_ITEMS,
            chars.len()
        ));
    }
    let mut perm = vec![usize::MAX; N_ITEMS];
    let mut seen_letters = [false; N_LETTERS];
    let mut used_items = [false; N_ITEMS];
    let mut unknown_slots = Vec::new();
    let mut non_letter_count = 0usize;
    for (slot, ch) in chars.into_iter().enumerate() {
        if ch.is_ascii_lowercase() {
            let letter = (ch as u8 - b'a') as usize;
            if letter >= N_LETTERS || seen_letters[letter] {
                return Err(format!("layout repeats or has an invalid letter {ch:?}"));
            }
            seen_letters[letter] = true;
            perm[letter] = slot;
        } else {
            non_letter_count += 1;
            if let Some(pi) = punctuation.iter().position(|&p| p == ch) {
                let item = N_LETTERS + pi;
                if used_items[item] {
                    return Err(format!("layout repeats punctuation {ch:?}"));
                }
                used_items[item] = true;
                perm[item] = slot;
            } else {
                unknown_slots.push(slot);
            }
        }
    }
    if seen_letters.iter().any(|seen| !seen) {
        return Err("layout must contain all 26 letters".to_string());
    }
    let remaining_items: Vec<usize> = (N_LETTERS..N_ITEMS)
        .filter(|&item| !used_items[item])
        .collect();
    if unknown_slots.len() != remaining_items.len() {
        return Err(format!(
            "layout must contain {} non-letter characters, got {}",
            punctuation.len(),
            non_letter_count
        ));
    }
    for (item, slot) in remaining_items.into_iter().zip(unknown_slots) {
        perm[item] = slot;
    }
    Ok(perm)
}

pub fn flat_share_from_config(cfg: &crate::config::Config) -> [f64; 4] {
    [
        *cfg.flat_share.get(&'P').unwrap_or(&0.18),
        *cfg.flat_share.get(&'R').unwrap_or(&0.25),
        *cfg.flat_share.get(&'M').unwrap_or(&0.28),
        *cfg.flat_share.get(&'I').unwrap_or(&0.29),
    ]
}

fn balance_guard_penalty(usage: &Usage, flat_share: &[f64; 4]) -> f64 {
    let mut pen = 0.0;
    for h in 0..2 {
        let total: f64 = usage[h].iter().sum();
        if total <= 0.0 {
            continue;
        }
        for fi in 0..4 {
            let share = usage[h][fi] / total;
            let floor = flat_share[fi] * BALANCE_FLOOR_SHARE;
            if share < floor {
                pen += ((floor - share) / floor).powi(2) * BALANCE_GUARD_WEIGHT;
            }
        }
    }
    pen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balance_guardrail_punishes_an_ignored_finger() {
        let flat = [0.09, 0.125, 0.14, 0.145];
        let mut usage = [[0.25; 4]; 2];
        assert_eq!(balance_guard_penalty(&usage, &flat), 0.0);
        usage[0][0] = 0.0;
        usage[0][1] = 0.30;
        usage[0][2] = 0.35;
        usage[0][3] = 0.35;
        assert!(balance_guard_penalty(&usage, &flat) > 1.0);
    }

    #[test]
    fn perm_of_matches_punctuation_by_identity_and_falls_back_to_order() {
        let punctuation = ['\'', ',', '.', '/'];
        let perm = perm_of("abcdefghijklmnopqrstuvwxyz',./", &punctuation).unwrap();
        assert_eq!(&perm[N_LETTERS..], &[26, 27, 28, 29]);

        let perm = perm_of("abcdefghijklmnopqrstuvwxyz,.'/", &punctuation).unwrap();
        assert_eq!(perm[N_LETTERS], 28);
        assert_eq!(perm[N_LETTERS + 1], 26);
        assert_eq!(perm[N_LETTERS + 2], 27);
        assert_eq!(perm[N_LETTERS + 3], 29);

        let perm = perm_of("abcdefghijklmnopqrstuvwxyz;,./", &punctuation).unwrap();
        assert_eq!(&perm[N_LETTERS..], &[26, 27, 28, 29]);

        let perm = perm_of("'bcdefghijklmnopqrstuvwxyza,./", &punctuation).unwrap();
        assert_eq!(perm[0], 26);
        assert_eq!(perm[N_LETTERS], 0);
        assert_eq!(perm[N_LETTERS + 1], 27);
        assert_eq!(perm[N_LETTERS + 2], 28);
        assert_eq!(perm[N_LETTERS + 3], 29);
    }

    #[test]
    fn canonical_punctuation_sorts_slots_without_moving_letters() {
        let mut perm: Vec<usize> = (0..N_ITEMS).collect();
        let letters = perm[..N_LETTERS].to_vec();
        perm[N_LETTERS..].copy_from_slice(&[29, 26, 28, 27]);
        canonical_punctuation(&mut perm);
        assert_eq!(&perm[..N_LETTERS], &letters[..]);
        assert_eq!(&perm[N_LETTERS..], &[26, 27, 28, 29]);
    }
}
