use std::collections::HashMap;
use std::path::PathBuf;

use shirolyzer::model::{conditions, gates, geometry};
use shirolyzer::scoring::{evaluate, scorer};
use shirolyzer::search::diversity::{self, Row};
use shirolyzer::{config, corpus};

mod common;

const SHIRO: &str = "bthcrmdisjnply;eougavkxz,q.wf/";

fn setup() -> (
    config::Config,
    geometry::Geometry,
    scorer::Tables,
    corpus::Corpus,
) {
    let cfg = config::load(Some(&common::reference_config())).expect("config");
    let geom = geometry::Geometry::new();
    let model = config::build_model(&cfg).expect("model");
    let gates = gates::Gates::from_config(&cfg);
    let conds = conditions::Conditions::from_config(&cfg, &geom);
    let tables = scorer::Tables::build(&model, &geom, &cfg, &gates, &conds).expect("tables");
    let paths: Vec<PathBuf> = cfg
        .primary_corpus
        .iter()
        .map(|e| cfg.corpus_path(e))
        .collect();
    let corpus = corpus::load_many(&paths).expect("corpus");
    (cfg, geom, tables, corpus)
}

#[test]
fn tables_have_expected_shape_and_values() {
    let (_cfg, _geom, tables, _corpus) = setup();
    assert_eq!(tables.big.len(), 31 * 31);
    assert_eq!(tables.tri.len(), 31 * 31 * 31);
    let tri = |a: usize, b: usize, c: usize| tables.tri[a * 961 + b * 31 + c];
    let cases = [
        ((0, 0, 0), 4.800000000000001),
        ((0, 1, 2), 13.583620387057007),
        ((5, 10, 20), 7.101148117967329),
        ((10, 10, 10), 4.2),
        ((30, 30, 30), 1.56),
        ((29, 28, 27), 4.646922177562787),
    ];
    for ((a, b, c), expected) in cases {
        assert!((tri(a, b, c) - expected).abs() < 1e-12, "{a},{b},{c}");
    }
    let big = |a: usize, b: usize| tables.big[a * 31 + b];
    for ((a, b), expected) in [
        ((0, 0), 3.0),
        ((0, 1), 2.583620377973183),
        ((5, 10), 2.283062007216651),
        ((30, 30), 0.0),
        ((29, 28), 3.576544872166762),
    ] {
        assert!((big(a, b) - expected).abs() < 1e-12, "{a},{b}");
    }
}

#[test]
fn space_trigrams_are_scored_consistently() {
    let (cfg, geom, tables, _) = setup();
    let model = config::build_model(&cfg).expect("model");
    let gates = gates::Gates::from_config(&cfg);
    let conds = conditions::Conditions::from_config(&cfg, &geom);

    let mut letters = HashMap::new();
    for (ch, count) in [('a', 10.0), ('b', 8.0), ('c', 6.0)] {
        letters.insert(ch, count);
    }
    let mut trigrams = HashMap::new();
    for (ngram, count) in [
        (('a', ' ', 'b'), 10.0),
        ((' ', 'a', 'b'), 5.0),
        (('a', 'b', ' '), 7.0),
        ((' ', ' ', 'a'), 1.0),
        (('a', 'b', 'c'), 3.0),
    ] {
        trigrams.insert(ngram, count);
    }
    let corpus = corpus::Corpus::new(letters, HashMap::new(), trigrams);

    let primary = evaluate::score_layout(SHIRO, &corpus, &tables);
    let perm = evaluate::perm_of(SHIRO, &cfg.punctuation).expect("perm");
    let flat = evaluate::flat_share_from_config(&cfg);
    let (w_balance, w_hand) = cfg.balance_weights();
    let ev = evaluate::Evaluator::new(
        &corpus,
        &tables,
        &model,
        &cfg.punctuation,
        flat,
        w_balance,
        w_hand,
    )
    .expect("evaluator");
    assert!(
        (ev.weighted(&perm) / ev.n_tri - primary).abs() < 1e-12,
        "generator trigram score disagrees with score_layout"
    );

    let breakdown = shirolyzer::analysis::analyze::score_breakdown(
        SHIRO, &corpus, &tables, &model, &geom, &gates, &conds,
    );
    assert!(
        breakdown.space > 0.0,
        "space costs must reach the breakdown"
    );
    assert!((breakdown.total - primary).abs() < 1e-12);
    assert!(
        (breakdown.sum() - primary).abs() < 1e-9,
        "sum={} primary={} breakdown={:?}",
        breakdown.sum(),
        primary,
        breakdown
    );
}

#[test]
fn balance_guard_is_off_without_a_configured_balance_weight() {
    let (cfg, _geom, tables, corpus) = setup();
    assert_eq!(cfg.balance_weights(), (0.0, 0.0));
    let shipped = config::load(None).expect("shipped config");
    assert!(shipped.balance_weights().0 > 0.0);

    let model = config::build_model(&cfg).expect("model");
    let flat = evaluate::flat_share_from_config(&cfg);
    let mut usage = [[0.25; 4]; 2];
    usage[0][0] = 0.0;
    usage[0][1] = 0.30;
    usage[0][2] = 0.35;
    usage[0][3] = 0.35;

    let off = evaluate::Evaluator::new(&corpus, &tables, &model, &cfg.punctuation, flat, 0.0, 0.0)
        .expect("evaluator");
    assert_eq!(off.penalty_from_usage(&usage), 0.0);

    let on = evaluate::Evaluator::new(&corpus, &tables, &model, &cfg.punctuation, flat, 0.4, 0.5)
        .expect("evaluator");
    assert!(on.penalty_from_usage(&usage) > 1.0);
}

#[test]
fn trigram_categories_are_exclusive_and_repeats_overlap() {
    let (_cfg, geom, tables, corpus) = setup();
    let pats = shirolyzer::analysis::analyze::trigram_patterns(
        SHIRO,
        &corpus,
        &tables,
        &geom,
        _cfg.redirect_tiers.as_ref(),
        _cfg.sfs_tiers.as_ref(),
    );

    let sft = pats.get("sft").copied().unwrap_or(0.0);
    let sfb_tri = pats.get("sfb_tri").copied().unwrap_or(0.0);
    let sfb_sft = pats.get("sfb_sft").copied().unwrap_or(0.0);
    assert!((sfb_sft - (sft + sfb_tri)).abs() < 1e-9);

    let exclusive = [
        "alternate",
        "inroll",
        "outroll",
        "onehand",
        "redirect",
        "redirect_weak",
        "sft",
        "sfb_tri",
        "other",
    ];
    let total: f64 = exclusive
        .iter()
        .map(|key| pats.get(*key).copied().unwrap_or(0.0))
        .sum();
    assert!((total - 100.0).abs() < 1e-9);

    assert!(
        pats.get("repeat").copied().unwrap_or(0.0) > 0.0,
        "repeat must remain visible as an overlapping diagnostic"
    );

    let tiers = _cfg.redirect_tiers.as_ref().expect("redirect tiers");
    let mut tier_total = 0.0;
    for (i, tier) in tiers.tiers().iter().enumerate() {
        let patterns: f64 = tier
            .iter()
            .map(|pattern| {
                pats.get(&shirolyzer::model::redirect::pattern_key(*pattern))
                    .copied()
                    .unwrap_or(0.0)
            })
            .sum();
        let reported = pats
            .get(&format!("redirect_tier_{}", i + 1))
            .copied()
            .unwrap_or(0.0);
        assert!((patterns - reported).abs() < 1e-9, "tier {}", i + 1);
        tier_total += reported;
    }
    let unclassified = pats.get("redirect_unclassified").copied().unwrap_or(0.0);
    let total_redirects = pats.get("total_redirects").copied().unwrap_or(0.0);
    assert!((tier_total + unclassified - total_redirects).abs() < 1e-9);
}

#[test]
fn diversity_keeps_only_comparable_distinct_layouts() {
    let reference = Row::new("ref", 3.5202, Some(3.7048), SHIRO);
    let near = Row::new(
        "near",
        3.5210,
        Some(3.7050),
        "bthcrmdisjnply;eougavkxz,q.fw/",
    );
    let far = Row::new(
        "far",
        3.5215,
        Some(3.7060),
        "qwertyuiopasdfghjkl;zxcvbnm,./",
    );
    let outside = Row::new(
        "outside",
        3.5230,
        Some(3.7048),
        "abcdefghijklmnopqrstuvwxyz;/,.",
    );
    let rows = vec![
        reference.clone(),
        near.clone(),
        far.clone(),
        outside.clone(),
    ];
    let (selected, truncated) =
        diversity::select_valid_layouts(&rows, &reference, 0.002, 0.005, 4, 8);
    assert!(!truncated);
    let layouts: Vec<&str> = selected.iter().map(|r| r.layout.as_str()).collect();
    assert_eq!(layouts.first().copied(), Some(SHIRO));
    assert!(layouts.contains(&far.layout.as_str()));
    assert!(!layouts.contains(&near.layout.as_str()));
    assert!(!layouts.contains(&outside.layout.as_str()));
}

#[test]
fn cross_hand_alt_fingers_reach_the_scorer() {
    let mut cfg = config::load(Some(&common::reference_config())).expect("config");
    let h = geometry::key_index("H").unwrap();
    let y = geometry::key_index("Y").unwrap();
    let li = geometry::parse_finger8("LI").unwrap();
    let lm = geometry::parse_finger8("LM").unwrap();
    cfg.alt_fingers = vec![
        config::AltRule {
            keys: vec!['H'],
            fingers: vec![li],
            mode: config::AltMode::Allow,
        },
        config::AltRule {
            keys: vec!['Y'],
            fingers: vec![lm],
            mode: config::AltMode::Allow,
        },
    ];

    let geom = geometry::Geometry::new();
    let model = config::build_model(&cfg).expect("model");
    let gates = gates::Gates::from_config(&cfg);
    let conds = conditions::Conditions::from_config(&cfg, &geom);
    let tables = scorer::Tables::build(&model, &geom, &cfg, &gates, &conds).expect("tables");

    let big = tables.big_f[scorer::big_idx(h, y)] as usize;
    assert_eq!(big / scorer::FINGER_SLOTS, li);
    assert_eq!(big % scorer::FINGER_SLOTS, lm);

    let tri = tables.tri_f[scorer::tri_idx(h, y, h)];
    assert_eq!(tri, [li as u8, lm as u8, li as u8]);
}

#[test]
fn explicit_alt_rules_override_geometry_reachability() {
    let mut cfg = config::load(Some(&common::reference_config())).expect("config");
    let c = geometry::key_index("C").unwrap();
    let h = geometry::key_index("H").unwrap();
    let x = geometry::key_index("X").unwrap();
    let lr = geometry::parse_finger8("LR").unwrap();
    let li = geometry::parse_finger8("LI").unwrap();
    let lp = geometry::parse_finger8("LP").unwrap();
    cfg.alt_fingers = vec![
        config::AltRule {
            keys: vec!['H'],
            fingers: vec![li],
            mode: config::AltMode::Allow,
        },
        config::AltRule {
            keys: vec!['C', 'H', 'X'],
            fingers: vec![lr, li, lp],
            mode: config::AltMode::Allow,
        },
        config::AltRule {
            keys: vec!['H', 'X'],
            fingers: vec![li, lp],
            mode: config::AltMode::Allow,
        },
        config::AltRule {
            keys: vec!['H', 'X', 'X'],
            fingers: vec![li, lp, lp],
            mode: config::AltMode::Allow,
        },
        config::AltRule {
            keys: vec!['X', 'H', 'X'],
            fingers: vec![lp, li, lp],
            mode: config::AltMode::Allow,
        },
    ];

    let geom = geometry::Geometry::new();
    assert!(!geom.is_reachable(c, lr));
    assert!(!geom.is_reachable(x, lp));
    let model = config::build_model(&cfg).expect("model");
    let gates = gates::Gates::from_config(&cfg);
    let conds = conditions::Conditions::from_config(&cfg, &geom);
    let tables = scorer::Tables::build(&model, &geom, &cfg, &gates, &conds).expect("tables");

    let hx = tables.big_f[scorer::big_idx(h, x)] as usize;
    assert_eq!(hx / scorer::FINGER_SLOTS, li);
    assert_eq!(hx % scorer::FINGER_SLOTS, lp);

    let chx = tables.tri_f[scorer::tri_idx(c, h, x)];
    assert_eq!(chx, [lr as u8, li as u8, lp as u8]);
}

#[test]
fn fixed_config_forces_fingermap_fingers() {
    let path = shirolyzer::util::paths::repo_root().join("config/config.fixed.yaml");
    let cfg = config::load(Some(&path)).expect("fixed config");
    assert_eq!(cfg.fingering, config::FingeringMode::Fixed);

    let geom = geometry::Geometry::new();
    let model = config::build_model(&cfg).expect("model");
    let gates = gates::Gates::from_config(&cfg);
    let conds = conditions::Conditions::from_config(&cfg, &geom);
    let tables = scorer::Tables::build(&model, &geom, &cfg, &gates, &conds).expect("tables");

    for a in 0..30 {
        for b in 0..30 {
            let encoded = tables.big_f[scorer::big_idx(a, b)] as usize;
            assert_eq!(encoded / scorer::FINGER_SLOTS, cfg.fingermap[a], "{a}->{b}");
            assert_eq!(encoded % scorer::FINGER_SLOTS, cfg.fingermap[b], "{a}->{b}");
        }
    }
    for a in 0..30 {
        for b in 0..30 {
            for c in 0..30 {
                assert_eq!(
                    tables.tri_f[scorer::tri_idx(a, b, c)],
                    [
                        cfg.fingermap[a] as u8,
                        cfg.fingermap[b] as u8,
                        cfg.fingermap[c] as u8
                    ],
                    "{a}->{b}->{c}"
                );
            }
        }
    }
}
