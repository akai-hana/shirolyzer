<div align="center">

# shirolyzer【白ライザー】

###### Layout analyzer & generator based on preferential, context-dependent fingering. Initially built for the Shiro layout.

<!-- (image) -->

</div>

---

### Quick anchors

- [Introduction](#introduction)
    - [About 白ライザー](#about-白ライザー)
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

Set finger selection in `general.fingering`:

```yaml
general:
  fingering: flexible  # Default: any reachable finger, subject to alt_fingers
  # fingering: fixed    # Always use the fingermap and ignore alt_fingers
  alt_finger_penalty: 0.0  # Extra cost for each non-default finger (flexible only)
  rest_penalty: 0.2        # Extra effort for each non-rest key
```

- **`flexible`** lets the scorer choose a finger for each bigram or trigram, subject to `alt_fingers`. This supports context-dependent analysis. `alt_finger_penalty` adds a cost for each non-default finger. A positive value favors layouts that also perform well with the fixed fingermap.
- **`fixed`** assigns every key to its `fingermap` finger and ignores alternate-finger rules. This makes the metrics easier to compare with fixed-fingering analyzers such as oxeylyzer. Conditions and the fitted model still apply.

`general.rest_penalty` adds a fixed effort cost to every key outside the geometry's rest keys. Its default is `0.0`. The shipped configuration uses `0.2`, calibrated so the most frequent letter prefers a rest position. This cost affects key effort, but scissor severity bands still use geometry-only key cost. `config.fixed.yaml` sets the penalty to `0.0` for fair comparisons with external fixed-fingering analyzers.

`general.sfs_scale` multiplies the fitted repeat-free SFS trigram term. The default is `1.0`, which is the recommended value for the shipped model. Experiment configurations can raise it to test SFS as a stronger search term.

Two configurations are included:

- `config/config.yaml` uses flexible fingering by default.
- `config/config.fixed.yaml` uses fixed physical fingering, with no alternate-finger rules or hard-SFB constraint. It matches `config.yaml` except for these differences and `rest_penalty: 0.0`. A drift test checks that they stay in sync.

Select a configuration with `--config`:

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

`generate` runs random annealing, keeps the best distinct layouts, improves them with iterated local search (ILS), then fine-tunes the top results.

Useful flags:

- `--runs` (default `28`), `--iters` (default `200000`), `--ils` (default `8`): Set the number of restarts, annealing steps, and ILS rounds. `--ils` must be at least `1`. You can set `--runs 0` if you provide a seed layout or reference.
- `--ils-candidates` (default `4`): Choose how many top layouts to refine with ILS. Must be at least `1`. Candidates must differ in the placement of at least four letter keys. Differences in punctuation alone do not count.
- `--batch-size` (default `8`): Set the number of random starts per batch. Must be at least `1`. Starts run in parallel within each batch, while batches run one at a time so stopping rules can be checked between them.
- `--stop-hits` (default `0`, disabled): Stop when this many random starts independently reach the best letter placement.
- `--stop-stale-batches` (default `0`, disabled): Stop when the best primary score has not improved for this many batches in a row.
- `--time-budget` (for example, `90s`, `5m`, `1h`): Stop starting new work after the time limit and report the best result so far. Runs are sequential when this option is set. The limit must be greater than zero, finite, and no more than seven days. Invalid values are rejected before work starts.
- `--valid-tolerance` (default `0.002`), `--secondary-tolerance` (default `0.005`), `--min-layout-distance` (default `4`), `--max-valid` (default `8`): Control which near-equal, sufficiently different layouts appear in the valid-layout report. `--max-valid` must be at least `1`.
- `--secondary-rounds` (default: same as `--ils`): Set the number of perturbation rounds per candidate in the secondary phase. Set to `0` to score candidates without perturbing them.
- `--seed`: Reproduce a run. If omitted, a seed is generated and printed in the header. Reproduction commands in each layout’s `README.md` include the effective seed, saved config, and shell-safe quoting.
- `--verbose` / `-v`: List every distinct layout from the annealing stage, including its layout string, instead of only the top eight.

#### Per-layout artifact directories

Pass `--layout <name>` to `generate` to create a self-contained directory at `runs/<name>/`. The generator writes:

- `layout.txt`: The selected 30-character layout.
- `generate.txt` and `generate.json`: The full generation record.
- `analysis.txt` and `analysis.json`: Analysis of the selected layout.
- `config.yaml.bak`: The exact config snapshot used for the run.
- `README.md`: A summary of the layout, scores, settings, and reproduction command.
- `xkb/<name>` and `xkb/install.sh`: XKB symbols and an installer for the layout.

Directory names are converted to filesystem-friendly slugs. For example, `--layout "my layout"` writes to `runs/my_layout/`. `--name` remains an alias. Without `--layout`, output goes directly in `runs/`. Generated run directories are ignored by default. See `layouts/README.md`.

Artifacts are written atomically: each is first written to a temporary file in the destination directory, then renamed. This prevents an interrupted run from leaving a truncated text or JSON file. `generate.json` and `analysis.json` include `schema_version: 1`. JSON reports from `analyze`, `audit`, `apostrophe`, and `words --out-json` use the same schema version.

#### Starting layouts

Searches use random starting layouts by default. They use known layouts only when you ask:

- `--seed-layout "<30 characters>"`: Start from a layout you provide. Repeatable.
- `--seed-reference NAME`: Start from a named entry in the references file. Repeatable. An unknown name causes an error.
- `--seed-all-references`: Start from every reference that meets the configured hand restrictions.

Seed layouts that violate `hand_restrictions` are skipped with a warning. The references file is still used to name and de-duplicate results.

The `hits` column counts independent starts that reached the same letter placement, ignoring punctuation. Punctuation is placed in a standard arrangement after the letter search because punctuation does not affect the primary score.

#### Repeat-aware budget experiment

`config/experiments/repeat_aware.yaml` splits the sacrifice budget into repeat-free SFB/SFT, adjacent repeats, and repeat-free SFS. It sets `general.sfs_scale: 2.0`, making SFS a first-class search term.

The shipped config leaves these settings unset. It therefore keeps the legacy combined budget and `sfs_scale: 1.0`. The experiment seed list is `config/experiments/repeat_aware.seeds`, containing seeds `0 1 2`.

The SFS-weighted run changed only the `x` and comma placements. Its shipped-config primary score regressed by `0.000006`, so the change was rejected. The shipped layout and scoring path remain unchanged.

### Polishing

Polishing is enabled by default. Each round perturbs the best layout found so far, then quenches, anneals, and quenches again. Polishing stops when a round fails to improve the layout, so the number of rounds depends on the layout:

- `--polish-rounds` (default `unlimited`): Set the maximum rounds per candidate. Pass a number to set a limit, or `0` to disable polishing. Polishing stops early if a round finds no improvement. In the output, `rounds=1` means the first round found no improvement.
- `--polish-candidates` (default `4`): Set how many layouts to polish. Candidates use the same tolerance and diversity rules as the valid-layout report.

### Terminal output

`generate` prints a section for each stage:

- **Anneal**: Shows the best distinct layouts, sorted by primary score, and the number of starts that reached each layout (`hits`). `final` is the score tracked during annealing. `primary` is the score recalculated from scratch for the same layout. These scores are expected to match.
- **ILS**: Shows each candidate's score before and after refinement, plus the gain.
- **Polish**: Shows before-and-after scores and the number of rounds used for each candidate.
- **Secondary**: Shows candidates scored against the secondary corpora within the primary sacrifice budget. This section appears only when secondary corpora are configured. Each distinct letter placement is optimized once. The output does not repeat an ILS result and its unchanged polished copy, or layouts that differ only in punctuation.
- **Best layout**: Shows the selected layout using the same staggered geometry as `render`, along with any other valid layouts.

The footer lists the result files (`runs/generate_*.{txt,json}`, or `runs/<name>/generate.*` when using `--layout`), the `runs/latest` layout pointer, any layouts added to a reference file with `--append-references`, and the elapsed time. Appended layouts are named from `--layout` or `--name`, or as `shiro-<seed>` if neither is set.

Generation does not modify reference files by default. Use `--append-references PATH` to add new references to `PATH`. If the file does not exist, it is created atomically. If it does exist, it is validated before the search starts so malformed TOML is reported instead of overwritten.

Progress bars appear on stderr only when it is a terminal. Color appears only when stdout is a terminal. Set `NO_COLOR=1` to disable color. Piped or redirected output is plain text, and files written to `runs/` are always plain text.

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

The scoring model coefficients are in `config/model/`:

- `calibrated.json`: The fitted, audited reference model. The score baseline, `check-baseline`, `audit`, and tests depend on this file. Do not edit it by hand. Refit it using the tools in `fitting/`.
- `anchors.json`: Runtime audit anchors. The starting point for a fresh fit is `fitting/seed.json`.

Set `model.parameters_file` in the config to choose a file. To create a variant, copy `calibrated.json` and change the values you want. Roll preferences do not need a parameter file. Use [`roll_tiers`](#roll-tiers).

### Priority tiers

`priority_list` groups objective terms into ordered tiers, from most to least important. With N tiers, tier t (starting at 0) is multiplied by `1 + 0.5 * (N - t - 1)`. Earlier tiers therefore have more weight. Available terms are `sfbs-sfts`, `scissors`, `redirects`, `rolls`, `alternation`, and `finger_balance`.

```yaml
priority_list:
  - sfbs-sfts                  # x3.0
  - scissors                   # x2.5
  - redirects                  # x2.0
  - rolls                      # x1.5
  - [alternation, finger_balance]  # x1.0; tiers can include multiple terms
```

- The list is applied as written. To weight all terms equally, put them in one tier.
- Terms omitted from the list are disabled, with a multiplier of 0. `generate` prints a warning when this happens.
- `generate` prints the effective multipliers at the start of each run.
- Tiers scale entire categories. The model's cost curves, the `conditions` list, and `redirect_tiers` determine how costly individual patterns are within a category. For example, they determine which scissors are mild or severe and which redirects are worst.

### Redirect tiers

`redirect_tiers` ranks same-hand redirect patterns from most preferred to most avoided. Fingers are numbered separately for each hand: `1=index`, `2=middle`, `3=ring`, `4=pinky`. Each entry must describe a direction reversal, such as `1-2-1` or `2-1-3`.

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

`redirect_tier_weights` sets the base cost for each tier, in the same order as `redirect_tiers`. The `redirects` priority multiplier also applies. Tier 1 is free, and tiers 2 and 3 are small tie-breakers. The later tiers retain the original severity ordering. Unlisted same-hand turns receive the cost of the worst configured tier, so the last weight is also a fallback floor.

The current ordering reflects a user preference, not a search-tested optimum. The first tier is free, the next two distinguish near-equal options, and the remaining tiers preserve the older severity ranking. Run `just sweep` when changing the tier order or weights.

`redirect_scale` is a legacy global multiplier with a default of `1.0`. It works with older configs that do not define `redirect_tier_weights`, but cannot be combined with per-tier weights. With the old tier curve, it applied the calibrated `W_REDIRECT` to `W_REDIRECT_WEAK` endpoints evenly. The shipped config now uses explicit weights.

### SFS tiers

`sfs_tiers` ranks same-finger skipgrams (SFS) from most preferred to most avoided. An SFS is a three-finger pattern where the first and third physical fingers match and the middle finger differs, such as `1-2-1`.

The repeated outer finger determines the hand. Flexible fingering may place the middle key on the other hand, but the rank still describes the finger type. Patterns use the same per-hand numbering as `redirect_tiers`: `1=index`, `2=middle`, `3=ring`, `4=pinky`.

```yaml
sfs_tiers:
  - ["1-2-1"]                                      # index-middle-index
  - ["2-1-2", "2-3-2", "3-2-3", "1-1-1", "2-2-2"]  # adjacent; cross-hand index/middle
  - ["1-3-1", "3-1-3"]                             # index-ring
  - ["1-4-1", "4-1-4", "2-4-2", "4-2-4", "3-3-3"]  # pinky; cross-hand ring
  - ["3-4-3", "4-3-4", "4-4-4"]                    # ring-pinky; cross-hand pinky

sfs_tier_weights: [0.8, 1.0, 1.2, 1.6, 2.0]
```

`sfs_tier_weights` are multipliers, not fixed costs. They scale the existing distance-based SFS cost, which is `2.5` for near patterns and `3.5` for far patterns. This keeps the near/far distinction. The `sfbs-sfts` priority and `general.sfs_scale` also apply.

Weights must increase strictly from the best tier to the worst. Unlisted patterns keep a multiplier of `1.0`; unlike `redirect_tier_weights`, the last tier is not a fallback for unlisted patterns. If weights are omitted, the default multipliers range from `1.0` for the best tier to `2.0` for the worst.

This table covers all 16 possible rank patterns and is an experimental starting point, not part of the shipped config. The four same-rank patterns (`1-1-1`, `2-2-2`, `3-3-3`, `4-4-4`) describe a cross-hand middle finger of the same type. Three presses on one physical finger are classified as a same-finger trigram and never reach this classifier.

`analyze` reports repeat-free SFS shares by tier and pattern in the JSON fields `sfs_tier_N` and `sfs_A_B_C`. It also reports `sfs_unlisted` when a pattern is missing from the table. These fields use the same set as `sfs_true`. The legacy `sfs` category still includes repeated keys.

### Roll tiers

`roll_tiers` ranks directed same-hand finger pairs from most to least rewarded. A pair is written as `"from-to"` and uses the same per-hand numbering as the redirect tiers: `1=index`, `2=middle`, `3=ring`, `4=pinky`. For example, `"1-2"` means index then middle, while `"2-1"` means middle then index. Only neighboring fingers can roll.

```yaml
roll_tiers:
  - ["1-2"]            # index to middle: the most rewarded roll
  - ["2-1", "3-2"]     # middle to index and ring to middle
```

- With N tiers, tier t (starting at 0) earns a roll credit of `-0.60 * (N - t) / N` per pair. A single tier earns the full `-0.60`. The credit decreases with key distance and is multiplied by the `rolls` priority.
- A listed pair replaces the model's weight for that pair and direction (`r_MI`, `r_RM_in`, `r_RM_out`, `r_PR_in`, `r_PR_out`). Unlisted pairs keep their model weights. If `roll_tiers` is absent, the calibrated model is unchanged.
- Direction preferences for unlisted pairs depend on the weaker finger. Index and middle are equally weighted. Ring-to-middle is slightly preferred over middle-to-ring, and pinky-to-ring is strongly preferred over ring-to-pinky.
- This is a per-pair preference, not a redirect penalty. A redirect such as `1-2-1` still receives credit for each pair it contains. Use `redirect_tiers` and `redirect_tier_weights` to penalize redirects.
- `analyze` reports the share of letter bigrams in each tier and pair in the JSON fields `roll_tier_N` and `roll_A_B`.
- `roll_scale` is a top-level setting with a default of `1.0`. It scales roll credits without scaling the separate leap penalty. Use it for controlled roll-priority sweeps. Lowering `rolls` in `priority_list` scales both rolls and leaps. Use a config-variant sweep with `just sweep` to measure changes in rolls, redirects, and SFS together.

### Scissor tiers

`scissor_tiers` scales the continuous scissor cost by severity band. Bands are fixed, from mild to extreme. Each band is optional. An omitted band keeps a multiplier of `1.0`.

```yaml
scissor_tiers:
  - {band: mild, multiplier: 0.50}
  - {band: moderate, multiplier: 0.75}
  - {band: severe, multiplier: 1.00}
  - {band: extreme, multiplier: 0.12}
```

- The multiplier applies to pair strain before the `scissors` priority tier. This can make the worst forms rank near SFB/SFT while keeping mild stretches inexpensive.
- Band membership depends on intrinsic strain: mild is below `3`, moderate is below `5`, severe is below `8`, and extreme is `8` or higher. Multipliers do not change a scissor's band.
- `analyze` reports the count, share, weighted cost, and multiplier for each band.
- Hard conditions still forbid blocked scissors. A tier multiplier cannot make an impossible form reachable.

### Finger load and strength

`finger_balance` sets the target share of strokes for each finger. The shipped targets are P 9%, R 12.5%, M 14%, and I 14.5% on each hand:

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

`finger_balance_source` selects which fingering is used to calculate the balance penalty. The penalty is disabled whenever `finger_balance` is absent from `priority_list`, regardless of this setting.

- `chosen` (default): Runs the same context-dependent trigram dynamic program (DP) used by `analyze`, then counts the fingers it selects. It respects `alt_fingers` allow/block rules, geometry reachability, and the selected fingering mode. It does not bypass those rules or choose a fingering just to improve balance.
- `default`: Counts each letter's corpus frequency using the physical key's fixed fingermap finger. It ignores alternative and context-dependent fingerings.

For example, put `H` on a key whose physical fingermap finger is `RR`, and allow the left-index alternative:

```yaml
alt_fingers:
  - {ngram: [H], fingers: [LI], mode: allow}
```

With `finger_balance_source: default`, each `H` press counts toward `RR`. With `chosen`, the DP follows the allow rule, so those presses count toward `LI`. If the rule is removed, blocked, or unreachable, `chosen` falls back to the permitted fingering. If no alternative is available, it uses the physical fingermap. `default` does not change. Regression tests in `src/search/mod.rs` verify this difference and confirm that both modes respect the same allow/block and reachability rules.

`finger_strength` adds a frequency-weighted cost for the fingers selected by the DP for each corpus trigram. Bare `P`, `R`, `M`, and `I` values apply to both hands. Explicit values such as `LP` and `LR` override one hand. Values must be non-negative and default to `0`.

```yaml
finger_strength:
  P: 0.45
  R: 0.25
  M: 0.10
  I: 0.05
```

The strength vector is shared between hands. Higher values steer generation away from weaker or less comfortable fingers. This is a separate frequency-weighted objective. Each corpus trigram pays the strength cost of the fingers selected by the DP, so frequent letters and n-grams have more influence. Strength is not part of travel geometry. `analyze` reports it separately in `score_breakdown.finger_strength`. The separate `rest_penalty` preference is included in `key_effort`.

`finger_balance` is a tie-breaker, not a primary goal. When enabled, a guardrail adds a penalty if a finger's usage falls below half its configured target. This guardrail is part of the balance objective, so it is disabled when `finger_balance` is absent from `priority_list`.

### Preference calibration

The final weights were checked with the P1 sweep across SHaI and Douglas, using three seeds per variant:

```sh
python3 utils/preference_sweep.py \
  --variants config/experiments/preference_variants.yaml \
  --seeds 3 --runs 4 --iters 60000 --ils 2 --ils-candidates 2 \
  --secondary-rounds 1 --polish-rounds 1
```

Historical mean results for the selected layouts under the previous 5-tier redirect objective:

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

The shipped vector is on the measured boundary. Every variant that reduced redirects increased mild-scissor cost, which has higher priority. Softer redirect weights lowered scissor cost but raised the redirect rate by about 0.5 percentage points, undoing the P7 floor. No variant improved a higher-priority metric without worsening another, so the calibrated values remain unchanged and are pinned by tests.

The table uses the analyzer's legacy trigram same-finger share, `legacy_sfb_sft = legacy_sfb_tri + legacy_sft`. It is not conventional bigram SFB or the repeat-free `sfb_sft_true`.

On the current `shiro` layout, the legacy share is almost entirely adjacent repeated characters. The corpus has `6.67%` adjacent-repeat trigrams, matching `legacy_sfb_sft = 6.673%`. With flexible fingering, the repeat-free values are `sfb_true = 0`, `sft_true = 0`, and `sfs_true = 2.306%`. Conventional bigram SFB is `0.000%`. Do not compare the legacy fields directly with community SFS/SFB tables.

Final check on the retained `shiro` layout (`bthcrmdisjnply'eougavkxz,q.wf/`) using the shipped `rest_penalty: 0.2`:

- Primary: `4.558227`
- Secondary: `4.770269`
- True same-finger trigrams: `sfb_true = 0`, `sft_true = 0`, `sfb_sft_true = 0`
- `sfs_true`: `2.306%`
- Adjacent repeats (`repeat_adjacent`): `6.673%`
- Redirects: `3.956%`
- Rolls: `47.281%`
- Mild scissor cost: `0.181`
- Frequency-weighted strength: `0.176`
- `audit`: passed `166/166` rulings

A full search with this preference selects `ftrhcguenjsvld'oawpimzxky,.bq/`. It puts `e` on the right-middle rest key. Its primary score is `4.506751`, and its secondary score is `4.658233`.

Fixed-fingering mode is for diagnostics only. It is not an optimization target and must not be used to penalize context-dependent alternative fingering.

### Conditions

Condition rules run from top to bottom. The first matching rule applies. `allow: false` forbids a matching pattern; `allow: true` permits it. Unless `reverse: true` is set, a scissor rule matches both regular and reverse scissors.

`fingers` matches when either endpoint is in the listed set. Use `pairs` when both endpoints must match exactly. For example, `pairs: [[LR, LP], [RR, RP]]` matches ring/pinky pairs in either direction. Pair entries must use explicit hand and finger tokens.

Conditions apply only to same-hand key pairs. Cross-hand pairs are always allowed, so `pairs` must specify two fingers on the same hand. Configs with cross-hand pairs are rejected. A `fingers` set may include tokens from both hands because it matches either endpoint of a same-hand pair. Unsupported fields are rejected rather than ignored.

The shipped condition list is a built-in default and stays disabled because the fitted model already includes those rules. Editing the list enables the conditions engine for the edited list. The built-in defaults are in `src/config/mod.rs` and `utils/config.py`. A config that still matches those defaults remains disabled.

## Analysis

> Details about shirolyzer's layout analysis

The **shirolyzer** analyzer uses the generator's configuration, geometry, model, and fingering rules. It reports:

- Bigram categories, including SFBs, scissors, and stretches.
- Trigram patterns, including rolls, redirects, alternation, and the repeat-free same-finger metrics `sfb_true`, `sft_true`, `sfb_sft_true`, and `sfs_true`. Repeats are reported separately as `repeat_adjacent`, `repeat_skip`, and `repeat_all`.
- Legacy `sft`, `sfb_tri`, `sfb_sft`, and `sfs` values. The text report labels these `legacy_*`. They retain their budget meaning, but include repeated physical keys and are not conventional same-finger comparisons.
- If `redirect_tiers` is configured, redirect percentages by tier and pattern, plus `redirect_unclassified` for unlisted turns. The older `redirect` and `redirect_weak` categories remain as deprecated, overlapping diagnostics.
- If `sfs_tiers` is configured, repeat-free SFS percentages by tier and pattern, plus `sfs_unlisted` for unlisted patterns.
- If `roll_tiers` is configured, letter-bigram shares by roll tier and pair. The six directed pair shares (`roll_1_2` through `roll_4_3`) are always included in the JSON.
- Finger usage compared with the configured balance targets, and frequency-weighted strength costs for the most common letters, bigrams, and trigrams.
- A report-only Ctrl shortcut check for `z`, `x`, `c`, `v`, `t`, and `y`. It shows the physical key, hand, chosen and default finger, ring-alt availability, and whether left Ctrl (treated as LP) plus the key uses the same hand or finger. A shortcut on a pinky physical key can use that hand's ring finger, so it is not counted as a same-finger conflict.
- A report-only human-factors section covering cross-hand alt shares and contexts, dead punctuation keys, the unmodeled apostrophe, shifted symbols, and common punctuation bigrams.
- The pattern-model score, including priority-tier weighting.
- A per-term score breakdown. The JSON field `score_breakdown` and the text table show how key effort, pair terms, trigram terms, finger strength, gate penalties, and space costs combine to produce the primary score.

If no layout is specified, `analyze` uses the most recent `generate` result. The analyzer and generator use the same config, model, tables, and primary-sacrifice metrics. Tests pin space scoring and verify that the score breakdown reconstructs the primary score. Generated layouts also depend on the search budget, seed, and secondary objective.

### True same-finger metrics

True same-finger metrics use physical keys, not just finger numbers:

- `sfb_true`: Three distinct keys. Adjacent keys use the same selected finger, and the trigram is not a true SFT.
- `sft_true`: Three distinct keys, all using the same selected finger.
- `sfb_sft_true`: The sum of `sfb_true` and `sft_true`.
- `sfs_true`: Three distinct keys. The first and third use the same selected finger, and the middle finger differs.
- `repeat_adjacent`: An adjacent pair uses the same physical key.
- `repeat_skip`: The first and third keys are the same physical key, and the middle key differs.
- `repeat_all`: At least two keys in the trigram are the same physical key.

Repeats are not SFBs. A repeated physical key always uses the same finger, so it cannot be a same-finger risk across distinct keys. Legacy fields still count repeats because the primary-sacrifice budget intentionally includes them.

The text report and JSON show every true metric in three forms: the chosen flexible-DP fingering, the default fingermap as `<name>_default`, and the difference as `<name>_delta` (`chosen - default`). A negative delta means alternative fingering reduced the metric. Repeats do not depend on fingering, so their deltas are zero. These diagnostics do not change the primary score, budget, or fitted objective.

```sh
target/release/shirolyzer analyze "bthcrmdisjnply'eougavkxz,q.wf/"
target/release/shirolyzer worst "bthcrmdisjnply'eougavkxz,q.wf/"
```

On the shipped `shiro` layout, chosen flexible fingering reports `sfb_true = sft_true = sfb_sft_true = 0`, `sfs_true = 2.306%`, and `repeat_adjacent = 6.673%`. The default fingermap reports `sfb_true = 7.217%`, `sft_true = 0.213%`, and `sfs_true = 8.185%`. This shows the effect of alternative fingering captured by the flexible model.

### Human-factors diagnostics

The human-factors section is for reporting only. It does not change the primary score, budget, or search.

- **Cross-hand alt use:** Shows the total share of letter strokes, then each letter's chosen share, default-finger share, and most common contexts. On the shipped layout, `m` and `e` are the main cross-hand users. About `99.5%` of `m` uses the left index on physical `Y`; about `30.8%` of `e` uses the left index on physical `H`. The total is about `6.2%`.
- **Punctuation:** Lists every physical punctuation key that is unused in the current layout, the shifted symbol for each moved punctuation key, the apostrophe key, and a short fixed list of programming and prose bigrams that cross those keys. On the shipped layout, the unused keys are `G`, `B`, `M`, and `/`. The apostrophe is on `G` (`AC05`), and the generated XKB file also adds apostrophe keys on `AC11` and `LSGT`. `apostrophe` analysis and the final punctuation placement in `generate` evaluate apostrophe n-grams separately from the primary score.
- **Flow and finger travel:** Already account for cross-hand reach, and alternative fingering is not penalized. This section shows the tradeoffs but adds no cross-hand penalty or punctuation score.

### Common-word analysis

`words` scores a layout using a word-frequency list. Each line can contain `word count` or just `word`. Counts act as weights, so aggregate costs and feature rates represent common text rather than an unweighted dictionary.

The report includes weighted average bigram and trigram costs, true SFS, onehand, redirect, and repeat rates. It also lists the words that contribute the most cost or the most uncomfortable patterns. Apostrophes are scored on the layout's apostrophe key when one is present.

```sh
target/release/shirolyzer words \
  "ftrhcguenjsvld'oawpimzxky,.bq/" \
  --wordlist words.txt --limit 10000 --top 20
```

`--out-corpus` writes a parsed letter, bigram, and trigram corpus from the weighted word list. Pass that corpus to `generate` as a secondary corpus to include a common-word objective without changing the primary corpus:

```sh
target/release/shirolyzer words \
  "ftrhcguenjsvld'oawpimzxky,.bq/" \
  --wordlist words.txt --out-corpus /tmp/common-words
target/release/shirolyzer generate \
  --secondary-corpus /tmp/common-words
```

By default, this command is diagnostic. It does not change the primary score, generator objective, or stored baselines. To merge the output into the primary objective, use a weighted merge. Passing it directly as an extra `--primary-corpus` treats it as an additional corpus at full weight.

In a common-word review, a weighted blend reduced the named same-hand stretches but shifted cost to other frequent bigrams and raised the primary score. The shipped layout was therefore retained.

### Preference metrics

`analyze` writes a `preference` block for the primary corpus and, if configured, the secondary corpus. The text report shows a short summary. `--out-json` includes the full top-25 lists and all per-pattern values. These metrics are for observation only. They do not affect the score or change any baseline.

- `scissor_bands` groups scissors by intrinsic severity: `mild` below `3`, `moderate` from `3` to below `5`, `severe` from `5` to below `8`, and `extreme` at `8` or above. Each band includes its configured multiplier, count, share of corpus bigrams, and frequency-weighted cost. `scissor_categories` retains the existing category breakdown.
- `redirect_tiers` shows the count, share, weighted cost, and configured weight for each tier, plus a `patterns` map for individual turns. `redirect_unclassified` covers turns not in any configured tier.
- `rolls` shows the count, share, and weighted cost for the six directed adjacent-finger pairs, including pairs with zero cost.
- `top_letters` lists the 25 most frequent letters with their key, configured default finger, selected-finger distribution, and weighted strength.
- `top_bigrams` and `top_trigrams` list the 25 most frequent n-grams with their selected finger sequence, term cost, and category.
- `finger_strength` reports the frequency-weighted mean finger-strength penalty for letters, bigrams, and trigrams, plus the weighted distribution by finger. The vector comes from the top-level `finger_strength` mapping, or is zero if that mapping is omitted. This makes it possible to compare configs without changing code.

Use the calibration sweep to compare config variants across seeds and corpora:

```sh
just sweep --seeds 5 --out-json runs/preference_sweep.json
just sweep --variants sweep_variants.yaml --seeds 10
just sweep --variants config/experiments/redirect_variants.yaml --seeds 1 --iters 10000
```

`utils/preference_sweep.py` accepts a JSON or YAML list, or an object with a `variants` list. Each variant has a `name` and may have `overrides` using dotted YAML paths:

```yaml
- name: baseline
  overrides: {}
- name: redirect-floor
  overrides:
    redirect_tier_weights: [0.0, 0.05, 0.10, 2.0, 3.5, 5.0]
```

The script runs `generate` for each variant and seed, analyzes the selected layout with both corpora, and writes the generation rows and full preference blocks to one JSON file. Its search-budget flags match `generate`: `--runs`, `--iters`, `--ils`, `--ils-candidates`, `--batch-size`, `--secondary-rounds`, `--polish-rounds`, and `--time-budget`.

### Corpus provenance

`analyze` records a `corpus_provenance` block for the primary and secondary corpora. Each entry includes the resolved path, corpus kind, configured weight, per-file SHA-1 and combined hash, parser rule ID, normalization rule, and n-gram totals. The text report gives a short summary; `--out-json` contains the full record. Provenance does not affect scores.

`compare` can read an external comparison bundle with `--corpus-json FILE`. The file must be one JSON object with `letters`, `bigrams`, and `trigrams` maps from n-gram strings to counts. This input is only for comparison. It does not replace the native parser, and the config corpora still control generation and the shipped baseline.

## Known limitations

- **Repository-relative paths:** The default config, model, corpora, and `runs/` output root are resolved by `paths::repo_root()`. It searches the current directory's ancestors for a directory containing both `config/config.yaml` and `Cargo.toml`. If none is found, it uses the build-time repository path (`CARGO_MANIFEST_DIR`). Outside a checkout, the binary still uses the checkout it was built from. An installed or relocated binary needs `--config` and explicit output paths until a data-directory or output-root option is available. Relative geometry and model-parameter paths in a config resolve from the `config/` directory. Corpus entries resolve from the current directory, then the bundled `corpora/` root.
- **XKB output:** `xkb` writes symbols for hard-coded US ANSI rows, includes `us(basic)`, and adds the `AC11` and `LSGT` keys. Non-US layouts and non-ANSI physical geometry need manual changes. The generated `install.sh` assumes X11 with `setxkbmap` and `xkbcomp`. It does not support Wayland compositors.
- **Platform support:** Linux is the main tested platform, and CI runs Ubuntu. Other Unix-like systems may work but are not covered by CI. Windows is untested. The XKB install script is Unix-only.
- **Report-only heuristics:** Shortcut, human-factors, and some worst-case reports are diagnostic classifications, not scoring terms. `fixed` fingering is also a comparison mode, not an optimization target.
- **Corpus spaces:** Raw text splits at non-letters, and the bundled corpora contain no spaces. Parsed corpora may include spaces in bigrams and trigrams. These are scored as an implicit thumb key, but the default report does not exercise that path.

## Development

### Toolchain and CI

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, Clippy with `-D warnings`, the release test suite, and Python development-tool compile and import checks. `rust-toolchain.toml` pins Rust 1.99.1, and `requirements.txt` pins the Python tooling dependencies.

Build artifacts stay in the checkout's Cargo `target/` directory. If you reuse a copied `target/` directory or work in a shared tree with different file ownership, use a fresh directory to rule out stale-artifact failures:

```sh
CARGO_TARGET_DIR=/tmp/shirolyzer-target cargo test --release
```

### Tests and the reference model

`just check` runs the tests, Python development-tool import checks, `cargo fmt --check`, and Clippy.

Regression baselines (`config/baselines/score_baseline.json` and expected scores in `tests/`) measure a fixed reference model, not the live `config.yaml`. Tests build their config from `tests/fixtures/config.reference.yaml`, a frozen copy that uses `config/model/calibrated.json`. Cross-hand rules and hand restrictions are removed at test time.

Changes to `config/config.yaml` or priority tiers therefore do not break the test suite. Change the fixture and regenerate the baselines with `target/release/shirolyzer check-baseline --write` only when you intend to change what the reference model measures.

### Performance checks

`just bench` runs the scoring and search benchmark. `just bench-check` sets `SHIROLYZER_BENCH_ASSERT=1`, which applies generous regression limits to table building, full scoring, delta swaps, quenching, full-score quenching, annealing, and ILS round times.

The limits are intentionally loose. They catch major regressions without failing due to normal machine variation. Record the printed timings with any performance change. Current release reference timings on the development machine are about:

- Table build: `0.1 s`
- Delta-table build: `70 ms`
- Full score: `75 us`
- Delta swap: `13 us`
- Quench: `0.9 s`
- Full-score quench: `6.6 s`
- Annealing: `36k` iterations per second

### License

The Rust runtime, development tools, and shipped config are MIT licensed. See [LICENSE](LICENSE). Bundled corpora have separate provenance and licensing terms documented in [corpora/README.md](corpora/README.md).

---

<div align="center">

</> with <3 by [akai_hana](https://github.com/akai-hana)

</div>
