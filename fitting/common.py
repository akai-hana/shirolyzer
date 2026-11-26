"""Shared paths, bounds, and parameter I/O for the model-refitting tools."""
import json
import os
from pathlib import Path

from utils import comfort as cg
from utils import paths

MODEL_DIR = paths.MODEL_DIR
SEED_FILE = Path(__file__).resolve().parent / "seed.json"
WORK_DIR = Path(os.environ.get("SHIRO_FITTING_DIR", paths.RUNS_DIR / "fitting"))
REGULARIZATION = 0.02

FREEZE = {
    "e_dn": 0.14,
    "e_up_I": 0.08,
    "e_up_P": 1.0,
    "e_lat": 0.20,
    "r_MI": -0.275,
    "r_RM_in": -0.35,
    "r_RM_out": -0.20,
    "r_PR_out": -0.14,
    "r_PR_in": 0.06,
    "leap2": 0.15,
    "leap3": 0.35,
    "leap_P": 0.15,
}
CLAMP_TO_ONE = (
    "e_lat2",
    "e_unl",
    "e_dn2",
    "e_ov",
    "e_nd",
    "e_nd_rest",
    "e_ndgap",
    "shift_disc",
    "nd_waive",
    "shift_thr",
)


def work_dir():
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    return WORK_DIR


def input_parameters(name):
    work = WORK_DIR / name
    if work.exists():
        return work
    return MODEL_DIR / name


def output_parameters(name):
    return work_dir() / name


def load_parameters(path):
    d = json.load(open(path))
    th = cg.DEFAULT_PARAMETERS.copy()
    for i, name in enumerate(cg.PNAMES):
        if name in d:
            th[i] = d[name]
    return th


def save_parameters(th, path):
    json.dump({name: float(value) for name, value in zip(cg.PNAMES, th)}, open(path, "w"), indent=1)


def fit_bounds():
    lo, hi = cg.LO.copy(), cg.HI.copy()
    for name, value in FREEZE.items():
        i = cg.PNAMES.index(name)
        lo[i] = hi[i] = value
    for name in CLAMP_TO_ONE:
        i = cg.PNAMES.index(name)
        hi[i] = min(hi[i], 1.0)
    return lo, hi
