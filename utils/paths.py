"""Repository-relative path helpers for the retained development tools.

Paths are resolved from this module so the corpus parsers and model-refitting
tools behave the same regardless of the current working directory. The shipped
runtime is the Rust binary and does not use this module.
"""
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
SHIROLYZER_ROOT = REPO_ROOT
UTILS_DIR = REPO_ROOT / "utils"
CORPUS_ROOT = REPO_ROOT / "corpora"
CONFIG_DIR = REPO_ROOT / "config"
CONFIG_FILE = CONFIG_DIR / "config.yaml"
MODEL_DIR = CONFIG_DIR / "model"
RUNS_DIR = REPO_ROOT / "runs"
RESULTS_DIR = RUNS_DIR
XKB_DIR = RUNS_DIR
REFERENCES_FILE = CONFIG_DIR / "references.toml"


def repo_root():
    return REPO_ROOT


def corpus_root():
    return CORPUS_ROOT


def config_dir():
    return CONFIG_DIR


def model_dir():
    return MODEL_DIR


def runs_dir():
    return RUNS_DIR


def results_dir():
    return RUNS_DIR


def _slug(value):
    text = "".join(ch if ch.isalnum() else "_" for ch in str(value)).strip("_")
    return text or "layout"


def result_path(command, name=None, suffix=".txt"):
    """Return a default output path derived from the command and optional name."""
    stem = command if name is None else f"{command}_{_slug(name)}"
    return RUNS_DIR / f"{stem}{suffix}"
