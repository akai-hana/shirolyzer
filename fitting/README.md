# Model refitting

These are development tools for refitting the calibrated pattern model. They
are not used by the runtime commands or the test suite. The `shirolyzer` runtime
is the Rust binary built from this repository; the Python `fitting` and `utils`
modules exist only for these development tools and the corpus parsers.

Verify that the retained tools still import and compile after a code or layout
change:

```bash
python3 -m compileall -q fitting utils corpora
python3 -c "import fitting, utils.fitlib, utils.gateset"
```

Inputs are read from `config/model/` and `fitting/seed.json`. The shipped
coefficients are in `calibrated.json`; `seed.json` is the starting point for a
fresh fit. Outputs are written to `runs/fitting/`; set
`SHIRO_FITTING_DIR` to use another directory. Intermediate files in that
directory take precedence over the shipped seed and model files, so interrupted
runs can resume. `fit_rulings.py`/`global_polish.py` produce
`pattern_parameters_<TAG>.json`; `cutting_plane.py` produces
`cutting_plane_<TAG>.json`; `leave_one_out.py` produces
`leave_one_out_<TAG>_<PART>.json`.

Run from the repository root:

```bash
# Fit all active rulings (DISALLOW, GATES, TAG)
python3 -m fitting.fit_rulings A all Aall

# Global differential-evolution polish (TAG, MAXITER)
python3 -m fitting.global_polish Aall 60

# Leave-one-family-out check (DISALLOW, GATES, TAG, PART)
python3 -m fitting.leave_one_out A all Aall 0

# Compare geometry-only and explicit-gate rulings (TAG, DISALLOW, GATES)
python3 -m fitting.ablate Aall A all
```

`common.py` holds shared paths, parameter I/O, frozen bounds, and the
regularization constant. `cutting_plane.py` is a standalone cutting-plane fit.
After a successful fit, review the resulting parameters before copying them to
`config/model/calibrated.json` and regenerating the baseline.
