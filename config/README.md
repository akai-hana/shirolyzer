# Configuration

`config/config.yaml` is the active runtime configuration. Relative paths inside
a config file are resolved from this directory.

- `config.yaml` — shipped flexible-fingering configuration.
- `config.fixed.yaml` — fixed-fingermap comparison configuration. It mirrors
  `config.yaml` except for the intentional differences documented in its header
  (`fingering`, `rest_penalty`, `sfb_impossible`, and empty `alt_fingers`); a
  drift test keeps the two files in sync.
- `geometry/` — physical keyboard geometry files. `geometry/ansi.yaml` is the
  shipped ANSI geometry.
- `model/` — runtime-only fitted model parameters: `calibrated.json` is the
  live model and `anchors.json` holds the audit anchors. The fresh-fit starting
  point lives in `fitting/seeds/seed.json`.
- `references.toml` — named reference layouts and stored comparison scores.
- `baselines/` — regression baselines and audit rulings
  (`score_baseline.json`, `rulings.json`).
- `experiments/` — alternate configs, sweep variants, and seed lists for
  controlled experiments.

`generate --layout <name>` copies the active config to
`runs/<name>/config.yaml.bak`. The backup keeps the same relative paths and
is intended to be reusable with `--config`. Curated layouts under `layouts/`
keep their own tracked snapshots.
