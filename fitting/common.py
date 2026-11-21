"""Shared paths for the model-refitting tools."""
import os
from pathlib import Path

from utils import paths

MODEL_DIR = paths.MODEL_DIR
SEEDS_DIR = Path(__file__).resolve().parent / "seeds"
WORK_DIR = Path(os.environ.get("SHIRO_FITTING_DIR", paths.RUNS_DIR / "fitting"))


def work_dir():
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    return WORK_DIR


def input_parameters(name):
    work = WORK_DIR / name
    if work.exists():
        return work
    seed = SEEDS_DIR / name
    if seed.exists():
        return seed
    return MODEL_DIR / name


def output_parameters(name):
    return work_dir() / name
