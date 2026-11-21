<div align="center">

# shirolyzer【白ライザー】

###### Layout analyzer & generator based on preferential, context-dependent fingering. Initially built for the Shiro layout.

<!-- (image) -->

</div>

---

### Quick anchors

- [Introduction](#introduction)
    - [About 白ライザー](#about-白ライザー)
    - [Repository layout](#repository-layout)
- [Generation](#generation)
    - [Corpora](#corpora)
    - [Primary sacrifice](#primary-sacrifice)
    - [Apostrophe n-grams](#apostrophe-n-grams)
    - [Alt-fingers & Context](#alt-fingers--context)
    - [Generate scheduling](#generate-scheduling)
    - [Per-layout artifact directories](#per-layout-artifact-directories)
    - [Polishing](#polishing)
    - [Terminal output](#terminal-output)
    - [Measuring variance](#measuring-variance)
    - [Model parameters](#model-parameters)
    - [Priority tiers](#priority-tiers)
    - [Redirect tiers](#redirect-tiers)
    - [Roll tiers](#roll-tiers)
    - [Conditions](#conditions)
- [Analysis](#analysis)
    - [Common-word analysis](#common-word-analysis)
    - [Preference metrics](#preference-metrics)
    - [Corpus provenance](#corpus-provenance)
- [Known limitations](#known-limitations)
- [Development](#development)
    - [Tests and the reference model](#tests-and-the-reference-model)

---

# Introduction

## About 白ライザー

The **shirolyzer** is an alt keyboard layout analyzer and generator that is highly customizable to preferentials.

Mainly, it features user-defined condition/preference/restriction configuration in `config/config.yaml`:

**Physical layout and fingering**:

- Physical layout geometry is defined in `config/geometry/*.yaml`; the config selects one:
  ```yaml
  general:
    geometry: geometry/ansi.yaml
  ```
  Relative paths are resolved from the `config/` directory.
- Custom fingermap definition, using hand/finger tokens `LP/LR/LM/LI` and `RI/RM/RR/RP`.
- Finger rest keys definition.
- Alt-finger ngram rules that override the fingermap for specific physical-key sequences, including explicit cross-hand fingerings.
- Configurable fingering mode: context-dependent `flexible` or physical-fingermap `fixed` (`general.fingering`).
- Conditional preferences/restrictions for scissors, spread, separation, and crossing.

**Tuning**:

- Primary and secondary corpora, with weight-specific blending.
- Primary sacrifice limits, expressed as score and/or per-metric percentages.
- Optional per-hand character restrictions (`hand_restrictions`), so selected characters are only placed on one hand during generation.
- Priority tiers for selected objective terms and ranked redirect preference tiers.

## Repository layout

- `src/` — Rust runtime: CLI, model, search, analysis, and output.
- `config/` — active configuration, geometry, runtime model parameters,
  reference layouts, regression baselines, and experiment variants.
- `corpora/` — parsed Shai and Douglas corpora with their parsers.
- `runs/` — generated run artifacts, ignored by git.
- `layouts/` — curated layout artifacts; `layouts/shiro/` is the shipped layout.
- `research/` — findings, plans, and archived source material.
- `tests/`, `benches/`, `examples/` — regression tests, the scoring benchmark,
  and the fingering verifier.
- `fitting/`, `utils/` — retained Python development tooling. The shipped
  runtime is the Rust binary.

## Generation
> shirolyzer's layout generation capabilities and specifications

### Corpora

On layout generation, it is capable of taking corpora under different weightings:

- **Primary:** One or more primary corpora are evaluated together ("a priori") in a weighted blend (e.g. 100, 50:50, 50:25:25, 80:20:20).

- **Secondary:** Any number of corpora can optionally be evaluated _after_ the initial generation ("a posteriori"). The generator then optimizes for the secondary corpora without exceeding the allowed primary sacrifice.

By default a corpus `weight` is a raw-count multiplier: counts are scaled by the weight and then merged, so a larger corpus contributes more n-grams at the same weight. Set `normalize: true` on every entry when weights should act as mixture shares instead:

```yaml
general:
  primary_corpus:
    - {name: shai, weight: 1, normalize: true}
    - {name: douglas, weight: 1, normalize: true}
```

Normalization is applied per n-gram order (letters, bigrams, and trigrams), so equal weights blend distributions independently of raw corpus size. It does not change the score of a single corpus. Corpora passed with `--primary-corpus` or `--secondary-corpus` are merged at full weight without the config-level normalization flag.

Parsed corpora may include a literal space character in their n-grams. Space is scored as an implicit thumb key consistently by `generate`, `analyze`'s primary score, and the score breakdown. Raw text sources are lowercased, Unicode NFKD-normalized, stripped of combining marks, and split into maximal `[a-z]+` runs. Any remaining character outside that set breaks the run, so spaces, apostrophes, punctuation, digits, and non-Latin scripts do not create cross-boundary n-grams.

Accepted corpus inputs are a parsed directory (or its `parsed/` subdirectory) containing `letter_freq.json`, `bigram_freq.json`, and `trigram_freq.json`; a raw `.txt`, `.xz`, or `.zip` file; or, for `compare --corpus-json`, one external JSON bundle. Corpus directories must contain exactly one raw source, and ZIP archives must contain exactly one `.txt` member. All text must be valid UTF-8. Parsed and external counts must be finite and non-negative, and only lowercase letters (plus spaces in bigrams and trigrams) are counted; unsupported keys are ignored before totals are computed.

Inputs are capped at 64 MiB for a compressed archive, 256 MiB for decompressed or raw text, and 64 MiB for each JSON file. Files that exceed a limit are rejected before parsing.

### Primary sacrifice

`general.primary_sacrifice` accepts either a number/percentage (score only) or a mapping:

```yaml
general:
  primary_sacrifice:
    score: 0.00023%
    sfbs: 1%
    scissors: 1%
    redirects: 1%
    rolls: 1%
    alternation: 1%
    finger_balance: 1%
```

Percentages are relative to the best primary layout. Lower-is-better metrics (`sfbs`, `scissors`, `redirects`, `finger_balance`) may increase by the given percentage; higher-is-better metrics (`rolls`, `alternation`) may decrease by it. `sfb`, `sfts`, and `sfbs` are aliases for the combined SFB/SFT budget. That budget counts ordinary same-finger bigrams and adjacent same-finger trigrams (Sfb and BadSfb lumped together) at 1x, and true all-three-same-finger trigrams (Sft) at 2x. `score` is optional only when every metric is specified. `repeat_adjacent` (aliases `repeat`, `repeats`) and `sfs` (alias `sfs_true`) opt into the repeat-aware split: when either is present, `sfb_sft` is evaluated on repeat-free true SFB/SFT, and repeats and SFS get their own limits.

### Apostrophe n-grams

`general.apostrophe` adds a configurable apostrophe n-gram term. The weights are
relative frequency proxies; the overall `weight` scales their normalized
average. The configured punctuation must contain `'`.

```yaml
general:
  punctuation: "',./"
  apostrophe:
    weight: 0.05
    ngrams:
      - {text: "'s",  weight: 1.00}
      - {text: "n't", weight: 0.80}
      - {text: "'ll", weight: 0.35}
      - {text: "'re", weight: 0.30}
      - {text: "'d",  weight: 0.25}
      - {text: "'ve", weight: 0.20}
      - {text: "'m",  weight: 0.15}
      - {text: "n's", weight: 0.10}
```

`generate` adds the weighted term to the secondary score and uses it to place
punctuation on the cheapest of the four non-letter keys for each selected
layout. The generator's reported secondary score therefore includes the
apostrophe term; `analyze` still reports the Douglas-only secondary score used
by the reference baselines. `apostrophe` evaluates a layout directly: it lists
all 24 punctuation assignments and searches letter swaps that improve the
apostrophe cost while keeping the generator primary score within
`--primary-tolerance` (default `0.002`). Use `--apostrophe-to-letter` to also
test moving the apostrophe onto a letter key.

```sh
target/release/shirolyzer apostrophe "ftrhcguenjsvld'oawpimzxky,.bq/"
target/release/shirolyzer apostrophe "bthcrmdisjnply'eougavkxz,q.wf/" --apostrophe-to-letter --out-json apostrophe.json
```

### Alt-fingers & Context

The generator takes user-defined alt-fingers into account as optimization criteria. These override the selected fingermap.

Alts are defined from physical key positions rather than characters, so the generator can apply them to the evolving letter arrangement:

```yaml
alt_fingers:
  - {ngram: [F, J], fingers: [LP, RI], mode: allow}
  - {ngram: [S, T, R], fingers: [LR, LM, LI], mode: block}
```

- Matching is exact and ordered. A longer `allow` rule overrides shorter rules only where their matched ranges overlap; non-overlapping shorter rules remain active, and overlapping `block` rules all stay active.
- `allow` restricts an ngram to the listed fingering; `permit` (also spelled `license`) adds that fingering as an option without excluding others; `block` forbids that exact fingering while leaving other fingerings available.
- Listed fingers for `allow` are mandatory. An explicit rule never silently falls back to a different default fingermap.
- An explicit `allow` or `permit` rule also licenses a finger that geometry would otherwise mark unreachable; the normal travel weights still price that reach.
- When the same ngram is defined more than once, earlier definitions are preferred; later definitions act as fallbacks.
- Context-key defaults are listed first, followed by other fingers on the same hand as fallbacks.

#### Cross-hand fingerings

The default fingermap is same-hand: every key uses a finger on its own hand. Cross-hand fingering is opt-in through an explicit `alt_fingers` token, for example:

```yaml
alt_fingers:
  - {ngram: [H], fingers: [LI], mode: permit}
  - {ngram: [Y], fingers: [LI], mode: allow}
  - {ngram: [Y], fingers: [RM], mode: allow}
```

Internally the tokens map to eight finger states ordered by `hand * 4 + finger`: `LP=0`, `LR=1`, `LM=2`, `LI=3`, `RP=4`, `RR=5`, `RM=6`, `RI=7`. A bare `P/R/M/I` token still means the physical key's own hand, so the shipped fingermap and existing rules keep their same-hand meaning. Cross-hand travel is priced from absolute key/finger positions, not from a hand-relative mirror, and cross-hand states remain unavailable unless a rule explicitly allows them. An explicit `allow` or `permit` rule may name a finger outside the geometry reach map; the scorer then prices the reach with the normal travel weights instead of rejecting it. Same-hand pair terms use the fingering hand, so two cross-body keys typed by fingers of the same hand are still treated as a same-hand pair.

#### Fingering modes

Finger selection is user-defined through `general.fingering`:

```yaml
general:
  fingering: flexible   # default: any reachable finger, subject to alt_fingers
  # fingering: fixed    # always use the fingermap; ignore alt_fingers
  alt_finger_penalty: 0.0  # extra cost per non-default finger (flexible only)
  rest_penalty: 0.2        # extra key effort on every non-rest key
```

- `flexible` lets the scorer choose a finger per bigram/trigram, using `alt_fingers` as constraints. This is shirolyzer's context-dependent analysis. `alt_finger_penalty` adds a configurable cost for every non-default finger, so a positive value prefers layouts that remain strong when typed with the fixed fingermap.
- `fixed` forces every key to its `fingermap` finger. Alt rules are ignored, so the resulting metrics are directly comparable to fixed-fingering analyzers such as oxeylyzer. Conditions and the fitted model still apply.

`general.rest_penalty` (default `0.0`) adds a fixed key-effort cost to every
key that is not one of the geometry's rest keys. The shipped value `0.2` was
calibrated by sweeping the primary score until the most frequent letter prefers
a rest position. It is folded into key effort; scissor severity bands still use
the geometry-only key cost. `config.fixed.yaml` leaves it at `0.0` so
comparisons with external fixed-fingering analyzers remain apples-to-apples.

`general.sfs_scale` (default `1.0`) multiplies the fitted repeat-free SFS trigram term. Leave it at `1.0` for the shipped model; experiment configs may raise it to test whether SFS becomes a stronger search term.

Two configs are shipped:

- `config/config.yaml` — flexible (the default).
- `config/config.fixed.yaml` — fixed physical/default fingering with no alt rules
  and no hard-SFB constraint. It mirrors `config.yaml` except for those
  intentional differences (plus `rest_penalty: 0.0`), and a drift test enforces
  that.

Switch between them with `--config`:

```sh
shirolyzer analyze "layout" --config config/config.fixed.yaml
shirolyzer compare --config config/config.fixed.yaml
```

#### Reference scores and comparison configs

Scores stored in `config/references.toml` record the config that produced them with `score_config`:

- `shipped` — `config/config.yaml`, the flexible hard-SFB config used for the shipped layout.
- `reference` — a comparable flexible reference config.
- `permissive` — a config without the hard-SFB penalty, including fixed-fingering comparisons.

A stored score without `score_config` is rejected, and the `shiro` entry is pinned to the shipped config by the test suite. `compare` prints a warning when the active config sets `general.sfb_impossible: true`, because any layout with a conventional same-finger bigram receives the fixed hard-SFB penalty and the rows are not comparable. Use `config/config.fixed.yaml` or another permissive config for cross-layout score comparisons.

### Generate scheduling

`generate` runs random anneals, keeps the best distinct layouts, refines them
with iterated local search (ILS), and then polishes the near-equal winners.
Useful flags:

- `--runs` (default `28`), `--iters` (default `200000`), `--ils` (default `8`)
  — restart count, anneal length, and ILS rounds. `--ils` must be at least 1.
  `--runs 0` is valid when at least one seed layout or reference is supplied.
- `--ils-candidates` (default `4`) — how many top layouts advance to ILS.
  Must be at least 1. Candidates are chosen by letter placement diversity (at
  least four displaced letter keys), so layouts that differ only in punctuation
  are not treated as independent candidates.
- `--batch-size` (default `8`) — random starts per batch; must be at least 1.
  Batches run in parallel internally and sequentially with each other, which
  lets the stopping rules below run between batches.
- `--stop-hits` (default `0`, disabled) — stop once the best letter placement
  has been independently reached by this many random starts.
- `--stop-stale-batches` (default `0`, disabled) — stop once the best primary
  score has not strictly improved for this many consecutive batches.
- `--time-budget` (for example `90s`, `5m`, `1h`) — stop starting new work after
  this long and report the best result so far. Runs under a time budget execute
  sequentially instead of in parallel. The value must be finite, greater than
  zero, and no more than seven days; invalid values are rejected before work
  starts.
- `--valid-tolerance` (default `0.002`), `--secondary-tolerance` (default
  `0.005`), `--min-layout-distance` (default `4`), `--max-valid` (default `8`)
  — how near-equal, diverse layouts are collected into the valid-layout report.
  `--max-valid` must be at least 1.
- `--secondary-rounds` (default: same as `--ils`) — perturbation rounds per
  candidate in the secondary phase. `0` only scores the candidates.
- `--seed` — reproduce a run. Without it a seed is generated and printed in the
  header. Per-layout `README.md` reproduction commands include the effective
  seed, the saved config snapshot, and shell-safe quoting.
- `--verbose` / `-v` — list every distinct layout from the anneal stage with its
  layout string instead of only the top eight.

#### Per-layout artifact directories

Pass `--layout <name>` to `generate` to create a self-contained artifact
directory at `runs/<name>/`. The generator writes:

- `layout.txt` — the selected 30-character layout.
- `generate.txt` / `generate.json` — the full generation record.
- `analysis.txt` / `analysis.json` — the selected layout's analysis.
- `config.yaml.bak` — the exact config snapshot used for the run.
- `README.md` — a generated summary of the layout, scores, settings, and
  reproduction command.
- `xkb/<name>` / `xkb/install.sh` — XKB symbols and a per-layout installer.

The directory name is slugged for the filesystem, so `--layout "my layout"`
writes to `runs/my_layout/`. `--name` is kept as an alias. Without
`--layout`, output stays at the top level of `runs/`. Generated run
directories are ignored by default; see `layouts/README.md`.

Artifacts are written atomically (a temporary file in the destination
directory, then a rename), so an interrupted run cannot leave a truncated text
or JSON file behind. `generate.json` and `analysis.json` include
`schema_version: 1`; the JSON reports from `analyze`, `audit`, `apostrophe`,
and `words --out-json` use the same schema version.

#### Starting layouts

Searches start from random layouts only. Known layouts are never used as warm
starts unless you ask for them:

- `--seed-layout "<30 characters>"` — start from a layout you provide (repeatable).
- `--seed-reference NAME` — start from a named entry in the references file
  (repeatable; an unknown name is an error).
- `--seed-all-references` — start from every reference that satisfies the
  configured hand restrictions.

Seed layouts that violate `hand_restrictions` are skipped with a warning. The
references file is still used to name and de-duplicate results.

The `hits` column counts independent starts that reached the same letter
placement, ignoring punctuation. Punctuation is placed canonically in the
final layout after the letter search, because punctuation positions do not
affect the primary score.

#### Repeat-aware budget experiment

`config/experiments/repeat_aware.yaml` splits the sacrifice budget into repeat-free SFB/SFT, adjacent repeats, and repeat-free SFS, and sets `general.sfs_scale: 2.0` to make SFS a first-class search term. The shipped config leaves these unset, so it keeps the legacy combined budget and `sfs_scale: 1.0`. The experiment seed list is `config/experiments/repeat_aware.seeds` (seeds `0 1 2`).

The SFS-weighted run moved only the `x`/comma placement and regressed the shipped-config primary score by `0.000006`; it was rejected, so the shipped layout and scoring path are unchanged. See `research/findings/repeat_aware_experiment.md` for the metrics and decision.

### Polishing

Polishing is on by default. Each round perturbs the best layout found so far,
then quenches, anneals, and quenches again. It repeats until a round fails to
strictly improve the layout, so the number of rounds adapts to the layout
instead of being fixed:

- `--polish-rounds` (default `unlimited`) — maximum rounds per candidate. Pass a
  number to cap it, or `0` to disable polishing. Polishing always stops early
  once a round finds nothing better, so `rounds=1` in the output means the first
  round found no improvement.
- `--polish-candidates` (default `4`) — how many layouts are polished. They are
  selected with the same tolerance and diversity rules as the valid-layout
  report.

### Terminal output

`generate` prints one section per stage:

- **Anneal** — the best distinct layouts sorted by primary score, with the number
  of starts that reached each (`hits`). `final` is the score the search tracked
  while annealing and `primary` is the score recomputed from scratch for the
  same layout; the two are expected to match.
- **ILS** — each candidate's score before and after, and the gain.
- **Polish** — before/after scores and the rounds used per candidate.
- **Secondary** — candidates scored against the secondary corpora within the
  primary sacrifice budget (only when secondary corpora are configured). Each
  distinct letter placement is optimized once: an ILS result and its unchanged
  polished copy, or layouts that differ only in punctuation, are not repeated.
- **Best layout** — the selected layout drawn with the same staggered geometry as
  `render`, plus any other valid layouts alongside it.

The footer lists the result files (`runs/generate_*.{txt,json}`, or
`runs/<name>/generate.*` with `--layout`), the `runs/latest` layout
pointer, any layouts appended to a reference file when `--append-references`
is used (named from `--layout`/`--name`, or `shiro-<seed>` without one), and
the elapsed time. Generation does not modify any reference file by default.
Pass `--append-references PATH` to append new references to `PATH`; a missing
file is created atomically, and an existing file is validated before the
search starts so malformed TOML is reported instead of overwritten.

Progress bars are drawn on stderr, and only when it is a terminal. Color is used
only when stdout is a terminal; set `NO_COLOR=1` to turn it off. Piped or
redirected output is plain text, and the files written to `runs/` are always
plain.

### Measuring variance

`just variance` builds the release binary and runs `generate` once per seed with
`utils/compute_variance.py`, then reports the spread of
`best_primary`, its standard deviation, and the fraction of seeds within
`--tolerance` of the best result:

```sh
just variance --seeds 20
just variance --seeds 20 --runs 200 --iters 25000 --verbose
```

The script uses only the Python standard library. The recipe runs
`.venv/bin/python` by default; set `PYTHON=python3` to use another interpreter.
It is development tooling only and does not change the model or any baseline. Pass `--start-seed`, `--runs`, `--iters`, `--ils`,
`--ils-candidates`, `--batch-size`, `--stop-hits`, and
`--stop-stale-batches` to mirror the `generate` flags.

Measured on seeds `0..19` after the incremental-score fix (and before the
priority tiers were weighted), all runs reaching the
same letter placement. Re-run `just variance` after changing the objective:

| Budget | Spread | Std. dev. | Success rate |
| --- | --- | --- | --- |
| `--runs 28 --iters 200000` (default) | 0.000000000 | 0.000000000 | 100% |
| `--runs 200 --iters 25000` | 0.000000000 | 0.000000000 | 100% |
| `--runs 28 --iters 25000` | 0.005378908 | 0.001654132 | 85% |

With the shipped config (weighted priority tiers, `roll_tiers`, `redirect_tier_weights`),
seeds `0..3` at the default budget all reach the same layout; re-run
`just variance --seeds 20` to confirm on more seeds.

The default budget already reproduces the same optimum across every seed, and
the breadth-heavy budget matches it at roughly the same total iteration count.
Reducing the anneal depth alone is not enough, so the defaults stay at
`--runs 28 --iters 200000`, and the stopping rules stay disabled by default.

### Model parameters

The scoring model's coefficients live in `config/model/`:

- `calibrated.json` — the fitted and audited reference model. The score baseline,
  `check-baseline`, `audit` and the tests are tied to this file, so don't edit it
  by hand; refit it with the tools in `fitting/`.
- `anchors.json` — runtime audit anchors. The fresh-fit starting point is
  `fitting/seeds/seed.json`.

Point `model.parameters_file` in the config at the file to use. To make your own
variant, copy `calibrated.json` and change the numbers you care about. Roll
preferences don't need a parameter file: use [`roll_tiers`](#roll-tiers).

### Priority tiers

`priority_list` groups objective terms into ordered tiers, most important first.
With N tiers, tier t (0 = highest) is multiplied by `1 + 0.5 * (N - t - 1)`, so
earlier tiers weigh more. Terms: `sfbs-sfts`, `scissors`, `redirects`, `rolls`,
`alternation`, `finger_balance`.

```yaml
priority_list:
  - sfbs-sfts                  # x3.0
  - scissors                   # x2.5
  - redirects                  # x2.0
  - rolls                      # x1.5
  - [alternation, finger_balance]  # x1.0  (tiers can hold several terms)
```

- The list is always applied as written. To weight every term equally, put them
  all in a single tier.
- A term left out of the list is switched off (multiplier 0), and `generate`
  prints a warning when that happens.
- The effective multipliers are printed at the top of every `generate` run.
- Tiers scale a whole category. How bad an individual pattern is within it (for
  example harmless versus severe scissors, or which redirects are worst) comes
  from the model's cost curves, the `conditions` list and `redirect_tiers`.

### Redirect tiers

`redirect_tiers` ranks same-hand redirect patterns from most preferred to most avoided. Fingers are numbered per hand (`1=index`, `2=middle`, `3=ring`, `4=pinky`), and every entry must be a direction reversal such as `1-2-1` or `2-1-3`.

```yaml
redirect_tiers:
  - ["1-3-2", "3-1-2"]
  - ["1-2-1", "2-1-2", "1-3-1", "3-1-3"]
  - ["3-2-3", "2-3-2"]
  - ["2-1-3", "1-4-1"]
  - ["4-1-4", "4-2-4", "2-4-2"]
  - ["3-4-3", "4-3-4", "3-2-4", "4-2-3", "3-1-4"]

redirect_tier_weights: [0.0, 0.05, 0.10, 2.0, 3.5, 5.0]
```

`redirect_tier_weights` gives the base cost of each tier, aligned with `redirect_tiers`. The `redirects` priority multiplier still applies on top. Tier 1 is free, tiers 2 and 3 are small tie-breakers, and the later tiers follow the original severity ordering. Unlisted same-hand turns are charged the worst configured tier, so the weights also act as a fallback floor.

The current ordering is a user preference rather than a swept optimum: the first tier is free, the next two order near-equal alternatives, and the remaining tiers preserve the older severity ranking. Re-run `just sweep` when changing the tier ordering or weights.

`redirect_scale` is the legacy global multiplier (default `1.0`) and still works when `redirect_tier_weights` is absent, preserving old configs. It cannot be combined with per-tier weights. With the old tier curve it applied the calibrated `W_REDIRECT`–`W_REDIRECT_WEAK` endpoints evenly; the shipped config now uses explicit weights instead.

### SFS tiers

`sfs_tiers` ranks same-finger skipgrams (SFS) from most preferred to most avoided. An SFS is a triple whose first and third physical fingers match; the middle finger differs, such as `1-2-1`. The repeated outer finger fixes the hand; flexible fingering may put the middle key on the other hand, and its rank still describes the finger type. Patterns use the same per-hand numbering as `redirect_tiers` (`1=index`, `2=middle`, `3=ring`, `4=pinky`).

```yaml
sfs_tiers:
  - ["1-2-1"]                                      # index-middle-index
  - ["2-1-2", "2-3-2", "3-2-3", "1-1-1", "2-2-2"]  # adjacent; cross-hand index/middle
  - ["1-3-1", "3-1-3"]                             # index-ring
  - ["1-4-1", "4-1-4", "2-4-2", "4-2-4", "3-3-3"]  # pinky; cross-hand ring
  - ["3-4-3", "4-3-4", "4-4-4"]                    # ring-pinky; cross-hand pinky

sfs_tier_weights: [0.8, 1.0, 1.2, 1.6, 2.0]
```

`sfs_tier_weights` are **multipliers**, not absolute costs. They scale the existing distance-dependent base SFS cost (`2.5` near, `3.5` far), so the near/far distinction is preserved. The `sfbs-sfts` priority and `general.sfs_scale` still apply on top. Weights must increase strictly from the best tier to the worst. Unlisted patterns keep a multiplier of `1.0`; unlike `redirect_tier_weights`, the last tier is not an unlisted fallback. When the weights are omitted, the default multipliers span `1.0` at the best tier to `2.0` at the worst tier.

This table covers all 16 possible rank patterns. It is an experiment starting point, not part of the shipped config. The four same-rank triples (`1-1-1`, `2-2-2`, `3-3-3`, `4-4-4`) describe a cross-hand middle of the same finger type; three presses of one physical finger are a same-finger trigram and never reach this classifier. `analyze` reports repeat-free per-tier and per-pattern SFS shares (`sfs_tier_N` and `sfs_A_B_C` in the JSON) plus `sfs_unlisted` when a pattern is absent from the table; these use the same set as `sfs_true`. The legacy `sfs` category still includes repeated keys.

### Roll tiers

`roll_tiers` ranks directed same-hand finger pairs from the most to the least rewarded roll. A pair is `"from-to"` in the same per-hand numbering as the redirect tiers (`1=index`, `2=middle`, `3=ring`, `4=pinky`), so `"1-2"` is index then middle and `"2-1"` is middle then index. Only neighbouring fingers can roll.

```yaml
roll_tiers:
  - ["1-2"]            # index -> middle: the most rewarded roll
  - ["2-1", "3-2"]     # middle -> index and ring -> middle
```

- With N tiers, tier t (0 = highest) earns a roll credit of `-0.60 * (N - t) / N` per pair, so a single tier earns the full `-0.60`. The credit still fades with key distance and is multiplied by the `rolls` priority.
- A listed pair replaces the model's own weight for that pair and direction (`r_MI`, `r_RM_in`, `r_RM_out`, `r_PR_in`, `r_PR_out`). Unlisted pairs keep the model's weight, and the calibrated model is unchanged when `roll_tiers` is absent.
- The unlisted direction bias scales with the weaker finger: index<->middle is a tie, ring->middle is slightly preferred over middle->ring, and pinky->ring is strongly preferred over ring->pinky.
- This is a per-pair preference, not a redirect penalty: a redirect such as `1-2-1` still collects the credit of each pair it contains. To avoid redirects, use `redirect_tiers` and `redirect_tier_weights`.
- `analyze` reports the share of letter bigrams in each tier and each pair (`roll_tier_N` and `roll_A_B` in the JSON).
- `roll_scale` (top-level, default `1.0`) multiplies roll credits without scaling the separate leap penalty. Use it for controlled roll-priority sweeps; lowering `rolls` in `priority_list` still scales both rolls and leaps. See [`research/findings/roll_scale_experiment.md`](research/findings/roll_scale_experiment.md) for the roll-scale sweep and the residual redirect/SFS audit.

### Scissor tiers

`scissor_tiers` scales the continuous scissor cost by severity band. Bands are
fixed, from mild to extreme, and every name in the list is optional; an omitted
band keeps a multiplier of `1.0`.

```yaml
scissor_tiers:
  - {band: mild, multiplier: 0.50}
  - {band: moderate, multiplier: 0.75}
  - {band: severe, multiplier: 1.00}
  - {band: extreme, multiplier: 0.12}
```

- The multiplier is applied to the pair strain before the `scissors` priority tier, so the worst forms can rank near SFB/SFT while mild stretches stay cheap.
- Band membership comes from intrinsic strain: mild below `3`, moderate below `5`, severe below `8`, and extreme at `8` or above. Multipliers do not move a scissor between bands.
- `analyze` reports count, share, weighted cost, and multiplier for every band.
- Hard conditions still forbid blocked scissors; a tier multiplier never makes an impossible form reachable.

### Finger load and strength

`finger_balance` sets the target share of strokes for each finger. The shipped
target is P 9%, R 12.5%, M 14%, I 14.5% on both hands:

```yaml
finger_balance:
  LP: 9
  LR: 12.5
  LM: 14
  LI: 14.5
  RP: 9
  RR: 12.5
  RM: 14
  RI: 14.5
```

`finger_balance_source` selects which fingering supplies the load used by the
balance penalty. The penalty is off whenever `finger_balance` is absent from
`priority_list`, regardless of this setting.

- `chosen` (default): run the same context-dependent trigram DP used by
  `analyze`, then accumulate the fingers it actually selected. It respects
  `alt_fingers` allow/block rules, geometry reachability, and the selected
  fingering mode. It does not bypass those rules and does not invent a
  fingering just to improve balance.
- `default`: accumulate each letter's corpus frequency on the physical key's
  fixed fingermap finger. Alternative and context-dependent fingerings are
  ignored.

For example, place `H` on a key whose physical fingermap finger is `RR`, and
allow the left-index alternative:

```yaml
alt_fingers:
  - {ngram: [H], fingers: [LI], mode: allow}
```

With `finger_balance_source: default`, every `H` press contributes to `RR`.
With `chosen`, the DP follows the allowed rule and those same `H` presses
contribute to `LI`. If the rule is removed, blocked, or the alternative is
unreachable, `chosen` falls back to the permitted fingering (the physical
fingermap when no alternative is available); `default` is unchanged either
way. The regression tests in `src/search.rs` pin this difference and verify
that both modes respect the same allow/block and reachability rules.

`finger_strength` adds a frequency-weighted cost to each corpus trigram for the
fingers the DP selects. Bare `P`/`R`/`M`/`I` apply to both hands; explicit
`LP`/`LR`/... tokens override one hand. Values are non-negative and default to
0:

```yaml
finger_strength:
  P: 0.45
  R: 0.25
  M: 0.10
  I: 0.05
```

The strength vector is shared by both hands. Higher values steer generation
away from weak or uncomfortable fingers. This is a separate
frequency-weighted objective: each corpus trigram pays the strength cost of
the fingers the DP actually selects, so top letters and n-grams dominate the
result. Strength is not folded into travel geometry, and `analyze` reports the
strength contribution separately in `score_breakdown.finger_strength`. The
separate `rest_penalty` preference is included in `key_effort`.

`finger_balance` is demoted to a tie-breaker tier. It is not a primary goal,
but when it is enabled a guardrail keeps every finger from being ignored:
usage below half of its configured target receives an additional penalty. The
guardrail is part of the balance objective, so it is off when `finger_balance`
is omitted from `priority_list`.

### Preference calibration

The final weights were checked with the P1 sweep across SHaI and Douglas using
three seeds per variant:

```sh
python3 utils/preference_sweep.py \
  --variants config/experiments/preference_variants.yaml \
  --seeds 3 --runs 4 --iters 60000 --ils 2 --ils-candidates 2 \
  --secondary-rounds 1 --polish-rounds 1
```

Historical mean results on the selected layouts under the previous 5-tier
redirect objective:

| Variant | Trigram same-finger | Redirects | Mild scissors | Strength |
|---------|-------------------:|----------:|--------------:|---------:|
| shipped (`P .45/R .25/M .10/I .05`) | 6.689 | 2.202% | 0.174 | 0.179 |
| `strength-low` | 6.685 | 1.766% | 0.245 | 0.131 |
| `strength-index` | 6.685 | 1.840% | 0.245 | 0.153 |
| `strength-high` | 6.686 | 1.649% | 0.237 | 0.250 |
| `redirect-soft` | 6.693 | 2.698% | 0.121 | 0.178 |
| `redirect-steep` | 6.680 | 1.315% | 0.249 | 0.184 |
| `scissor-extreme-mid` | 6.691 | 2.229% | 0.201 | 0.176 |
| `roll-ring-middle` | 6.686 | 1.923% | 0.216 | 0.181 |

The shipped vector sits on the measured boundary: every variant that lowered
redirects paid for it with a higher mild-scissor cost, which has higher
priority. Softening redirect weights lowered scissor cost but raised the
redirect rate by about 0.5 percentage points, undoing the P7 floor. No variant
improved a higher-priority metric without regressing another, so the calibrated
values are retained and pinned by tests.

The table above uses the analyzer's legacy trigram same-finger share
(`legacy_sfb_sft = legacy_sfb_tri + legacy_sft`), not conventional bigram SFB
and not the repeat-free `sfb_sft_true`. On the current `shiro` layout the legacy
share is almost entirely adjacent repeated characters: the corpus has `6.67%`
adjacent-repeat trigrams, matching `legacy_sfb_sft = 6.673%`, while the true,
repeat-free values are `sfb_true = 0`, `sft_true = 0`, and `sfs_true = 2.306%`
under flexible fingering. Conventional bigram SFB is `0.000%`. Do not compare
the legacy fields directly with community SFS/SFB tables.

Final check on the retained `shiro` layout
(`bthcrmdisjnply'eougavkxz,q.wf/`) under the shipped `rest_penalty: 0.2`:
primary `4.558227`, secondary `4.770269`, true same-finger trigrams
`sfb_true = 0`, `sft_true = 0`, `sfb_sft_true = 0`, `sfs_true = 2.306%`,
repeats `repeat_adjacent = 6.673%`, redirects `3.956%`, rolls `47.281%`,
mild scissor cost `0.181`, frequency-weighted strength `0.176`; `audit` passes
`166/166` rulings. A full search with this preference selects
`ftrhcguenjsvld'oawpimzxky,.bq/`, which puts `e` on the right-middle rest key:
primary `4.506751`, secondary `4.658233`.
Fixed-fingering mode is a diagnostic only; it is not an optimization target and
must not be used to penalize context-dependent alt fingering.

### Conditions

Condition rules are evaluated from top to bottom; the first matching rule wins. `allow: false` forbids a matching pattern and `allow: true` permits it. Unless `reverse: true` is specified, a scissor rule matches both regular and reverse scissors.

`fingers` matches when either endpoint is in the listed set. Use `pairs` when the rule must match both endpoints exactly, for example `pairs: [[LR, LP], [RR, RP]]` for ring/pinky pairs in either direction. Pair entries must use explicit hand/finger tokens.

All condition rules apply to same-hand key pairs. Cross-hand pairs are always allowed by this engine, so `pairs` must name two fingers on the same hand; cross-hand pairs are rejected at config load. A `fingers` set may list tokens from both hands because it matches either endpoint of a same-hand pair. Unsupported fields for a condition type are rejected instead of being silently ignored.

The shipped condition list is a built-in default and stays disabled because the fitted model already implements those native rules. Editing the list enables the conditions engine for the edited list; the built-in defaults are kept in `src/config.rs` (and `utils/config.py`) so a config that still matches them stays disabled.

## Analysis
> Details about shirolyzer's layout analysis

The **shirolyzer** analyzer uses the same configuration, geometry, model, and fingering rules as the generator. It reports:

- bigram categories such as SFBs, scissors, and stretches;
- trigram patterns including rolls, redirects, alternation, and the repeat-free true same-finger diagnostics `sfb_true`, `sft_true`, `sfb_sft_true`, and `sfs_true`; repeats are reported separately as `repeat_adjacent`, `repeat_skip`, and `repeat_all`;
- the legacy `sft`, `sfb_tri`, `sfb_sft`, and `sfs` values, shown as `legacy_*` in the text report; they retain their budget meaning but include repeated physical keys and are not conventional same-finger comparisons;
- when `redirect_tiers` is configured, per-tier and per-pattern redirect percentages plus `redirect_unclassified` for unlisted turns; the older `redirect`/`redirect_weak` categories remain as deprecated overlapping diagnostics;
- when `sfs_tiers` is configured, repeat-free per-tier and per-pattern SFS percentages plus `sfs_unlisted` for unlisted patterns;
- when `roll_tiers` is configured, the share of letter bigrams in each roll tier and pair; the six directed pair shares (`roll_1_2` ... `roll_4_3`) are always in the JSON;
- per-finger usage against the configured finger-balance targets, plus the
  frequency-weighted strength cost of the top letters, bigrams, and trigrams;
- a report-only Ctrl shortcut check for `z, x, c, v, t, y`: the physical key,
  hand, chosen and default finger, ring-alt availability, and whether left
  Ctrl (treated as LP) plus that key is same-hand or same-finger. A shortcut
  on a pinky physical key can use that hand's ring finger, so it is not counted
  as a same-finger conflict;
- a report-only human-factors section: cross-hand alt shares and contexts,
  dead punctuation keys, the unmodeled apostrophe, shifted symbols, and common
  punctuation bigrams;
- the pattern-model score, including priority-tier weighting;
- a per-term score decomposition (`score_breakdown` in JSON and a text table)
  that reconstructs the primary score from key effort, pair terms, trigram
  terms, the separate finger-strength objective, gate penalties, and space
  costs.

`analyze` uses the most recent `generate` result when the layout argument is omitted. The analyzer and generator share the same config, model, tables, and primary-sacrifice metrics; tests pin space scoring and verify that the score breakdown reconstructs the primary score. Generated layouts still depend on the search budget, seed, and secondary objective.

### True same-finger metrics

The true same-finger metrics use physical keys, not only finger numbers:

- `sfb_true`: three distinct keys, adjacent keys share the selected finger, and the trigram is not a true SFT.
- `sft_true`: three distinct keys, all three selected fingers are the same.
- `sfb_sft_true`: `sfb_true + sft_true`.
- `sfs_true`: three distinct keys, the first and third selected fingers are the same, and the middle finger differs.
- `repeat_adjacent`: an adjacent pair is the same physical key.
- `repeat_skip`: the first and third keys are the same physical key and the middle differs.
- `repeat_all`: any pair in the trigram is the same physical key.

Repeats are not SFBs: a repeated physical key always uses the same finger, so a repeat cannot be a same-finger risk on distinct keys. The legacy fields still count repeats because the primary-sacrifice budget intentionally does so.

Every true metric is reported three ways in the text report and JSON: the chosen flexible-DP fingering, the default fingermap as `<name>_default`, and the difference as `<name>_delta` (`chosen - default`). A negative delta means alt fingering reduced the metric. Repeats are fingering-independent, so their deltas are zero. These diagnostics are report-only: they do not change the primary score, the budget, or the fitted objective.

```sh
target/release/shirolyzer analyze "bthcrmdisjnply'eougavkxz,q.wf/"
target/release/shirolyzer worst "bthcrmdisjnply'eougavkxz,q.wf/"
```

On the shipped `shiro` layout the chosen flexible fingering reports `sfb_true = sft_true = sfb_sft_true = 0`, `sfs_true = 2.306%`, and `repeat_adjacent = 6.673%`. The default fingermap reports `sfb_true = 7.217%`, `sft_true = 0.213%`, and `sfs_true = 8.185%`, which is the alt-fingering effect the flexible model is designed to capture.

### Human-factors diagnostics

The human-factors section is report-only. It never changes the primary score, the budget, or the search.

- Cross-hand alt use lists the total share of letter strokes, then per-letter chosen share, default-finger share, and the top contexts. On the shipped layout `m` and `e` are the main cross-hand users (`m` is about `99.5%` left index on physical `Y`, `e` about `30.8%` left index on physical `H`, and the total is about `6.2%`).
- Punctuation reports every physical punctuation key that is dead in the current layout, the shifted symbol for each moved punctuation key, the apostrophe key, and a fixed short list of programming/prose bigrams that cross those keys. On the shipped layout the dead keys are `G`, `B`, `M`, and `/`; the apostrophe is on `G` (`AC05`), and the generated xkb file also adds apostrophe keys on `AC11` and `LSGT`; apostrophe n-grams are evaluated separately by `apostrophe` and by the final punctuation placement in `generate`, not by the primary score.
- Flow and finger travel already price cross-hand reach, and alt fingering is not penalised. This section exposes the tradeoff; it does not add a cross-hand penalty or a punctuation score.

### Common-word analysis

`words` scores a layout against a word-frequency list. Each line can be
`word count` or just `word`; frequencies are used as weights, so the aggregate
costs and feature counts describe common text rather than a flat dictionary.
The report includes weighted average bigram and trigram costs, true SFS,
onehand, redirect, and repeat rates, plus the words contributing the most cost
or the most uncomfortable patterns. Apostrophes are scored on the layout's
apostrophe key when present.

```sh
target/release/shirolyzer words \
  "ftrhcguenjsvld'oawpimzxky,.bq/" \
  --wordlist words.txt --limit 10000 --top 20
```

`--out-corpus` writes a parsed letter/bigram/trigram corpus from the same
weighted word list. That corpus can be passed to `generate` as a secondary
corpus, which lets a common-word objective participate in the search without
changing the primary corpus:

```sh
target/release/shirolyzer words \
  "ftrhcguenjsvld'oawpimzxky,.bq/" \
  --wordlist words.txt --out-corpus /tmp/common-words
target/release/shirolyzer generate \
  --secondary-corpus /tmp/common-words
```

The command is diagnostic by default. It does not change the primary score,
the generator objective, or the stored baselines. Merging the emitted corpus
into the primary objective requires a weighted merge; passing it directly as an
extra `--primary-corpus` treats it as an additional corpus at full weight. In
the common-word review a weighted blend reduced the named same-hand stretches
but shifted cost onto other frequent bigrams and raised the primary score, so
the shipped layout was retained. See
`research/findings/common_words_best_layout.md` for the measurements.

### Preference metrics

`analyze` also writes a `preference` block for the primary corpus and, when one
is configured, the secondary corpus. The text report prints a compact summary;
`--out-json` contains the full top-25 lists and all per-pattern values. These
metrics are observational: they do not feed back into the score or change any
baseline.

- `scissor_bands` groups scissors by intrinsic severity: `mild` below `3`,
  `moderate` from `3` to below `5`, `severe` from `5` to below `8`, and
  `extreme` at `8` or above. Each band reports its configured multiplier,
  count, share of corpus bigrams, and frequency-weighted cost.
  `scissor_categories` keeps the existing category breakdown.
- `redirect_tiers` reports count, share, weighted cost, and the configured
  weight for each tier, with a `patterns` map for the individual turn patterns.
  `redirect_unclassified` covers turns outside every configured tier.
- `rolls` reports count, share, and weighted cost for the six directed adjacent
  finger pairs, including pairs whose cost is zero.
- `top_letters` lists the 25 most frequent letters with their key, configured
  default finger, selected-finger distribution, and weighted strength.
- `top_bigrams` and `top_trigrams` list the 25 most frequent n-grams with the
  selected finger sequence, term cost, and category.
- `finger_strength` reports frequency-weighted mean finger-strength penalty for
  letters, bigrams, and trigrams, plus the per-finger weighted distribution.
  The vector comes from the top-level `finger_strength` mapping (zero when it
  is omitted), so configs can be compared without editing code.

Use the calibration sweep to compare config variants across seeds and both
corpora:

```sh
just sweep --seeds 5 --out-json runs/preference_sweep.json
just sweep --variants sweep_variants.yaml --seeds 10
just sweep --variants config/experiments/redirect_variants.yaml --seeds 1 --iters 10000
```

`utils/preference_sweep.py` accepts a JSON or YAML list (or an object
with a `variants` list). Each variant has a `name` and optional `overrides`
using dotted YAML paths:

```yaml
- name: baseline
  overrides: {}
- name: redirect-floor
  overrides:
    redirect_tier_weights: [0.0, 0.05, 0.10, 2.0, 3.5, 5.0]
```

The script runs `generate` for each variant/seed, analyzes the selected layout
with both corpora, and writes the generate rows plus the full preference blocks
to one JSON file. Search budget flags mirror `generate` (`--runs`, `--iters`,
`--ils`, `--ils-candidates`, `--batch-size`, `--secondary-rounds`,
`--polish-rounds`, `--time-budget`).

### Corpus provenance

`analyze` records a `corpus_provenance` block for the primary and secondary corpora. Each entry names the resolved path, corpus kind, configured weight, per-file SHA-1 and combined hash, parser rule id, normalization rule, and n-gram totals. The text report prints a compact summary; `--out-json` contains the full record. Provenance is observational and never changes a score.

`compare` can read an external comparison bundle with `--corpus-json FILE`. The file is a single JSON object with `letters`, `bigrams`, and `trigrams` maps from n-gram strings to counts. This is a comparison-only input: it does not replace the native parser, and the config corpora still drive generation and the shipped baseline.

## Known limitations

- **Repository-relative paths.** The default config, model, corpora, and
  `runs/` output root are resolved by `paths::repo_root()`. It searches the
  current directory's ancestors for a directory containing both
  `config/config.yaml` and `Cargo.toml`, then falls back to the build-time
  repository path (`CARGO_MANIFEST_DIR`). Invoked outside a checkout, a binary
  still uses the checkout it was built from; an installed or relocated binary
  needs `--config` plus explicit output paths until a data-directory or
  output-root option exists. Relative geometry and model-parameter paths in a
  config resolve from the `config/` directory; corpus entries resolve from the
  current directory, then the bundled `corpora/` root.
- **XKB output is US/ANSI-specific.** `xkb` writes symbols for the hard-coded
  US ANSI rows, includes `us(basic)`, and adds the `AC11`/`LSGT` extra keys.
  Non-US layouts and non-ANSI physical geometry need manual adaptation. The
  generated `install.sh` assumes X11 with `setxkbmap` and `xkbcomp`; Wayland
  compositors are not handled.
- **Platform support.** Linux is the primary tested platform; CI runs Ubuntu.
  Other Unix-like systems may work but are not covered by CI. Windows is
  untested, and the XKB install script is Unix-only.
- **Report-only heuristics.** Shortcut, human-factors, and some worst-case
  reports are diagnostic classifications, not scoring terms. `fixed` fingering
  is likewise a comparison mode, not an optimization target.
- **Corpus spaces.** Raw text splits at non-letters, and the bundled corpora
  contain no spaces. Parsed corpora may include spaces in bigrams and trigrams;
  those are scored as an implicit thumb key, but no default report exercises
  that path.

## Development

### Toolchain and CI

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, Clippy with
`-D warnings`, the release test suite, and the Python development-tool
compile/import checks. `rust-toolchain.toml` pins Rust 1.99.1, and
`requirements.txt` pins the Python tooling dependencies.

Build artifacts stay in Cargo's `target/` directory for the checkout. If you
reuse a copied `target/` or work in a shared tree with different file
ownership, point Cargo at a fresh directory to rule out stale-artifact
failures:

```sh
CARGO_TARGET_DIR=/tmp/shirolyzer-target cargo test --release
```

### Tests and the reference model

`just check` runs the tests, the Python development-tool import check,
`cargo fmt --check`, and `clippy`. The regression
baselines (`config/baselines/score_baseline.json`, the expected scores in `tests/`) measure
a fixed reference model, not your live `config.yaml`. The tests build their
config from `tests/fixtures/config.reference.yaml`, a frozen copy that uses
`config/model/calibrated.json`, with cross-hand rules and hand restrictions
stripped at test time.

Editing `config/config.yaml` or the priority tiers therefore never breaks
the suite. Only change the fixture, and regenerate the baselines
(`target/release/shirolyzer check-baseline --write`), when you deliberately
change what the reference model measures.

### Performance checks

`just bench` runs the scoring and search benchmark. `just bench-check` sets
`SHIROLYZER_BENCH_ASSERT=1`, which applies generous regression ceilings to the
table build, full score, delta swap, quench, full-score quench, anneal, and ILS
round timings. The ceilings are intentionally loose so they catch order-of-
magnitude regressions without failing on normal machine variance. Record the
printed timings with any performance change; the current release reference is
roughly a 0.1 s table build, 70 ms delta-table build, 75 us full score, 13 us
delta swap, 0.9 s quench, 6.6 s full-score quench, and 36k anneal iterations
per second on the development machine.

### License

The Rust runtime, development tooling, and shipped configuration are MIT
licensed; see [LICENSE](LICENSE). Bundled corpora have their own provenance and
licensing terms documented in [corpora/README.md](corpora/README.md).

---

<div align="center">

</> with <3 by [akai_hana](https://github.com/akai-hana)

</div>
