"""Fit pattern parameters to all active rulings (gates as explicit +12 context table)."""
import sys
import time

import numpy as np
from scipy.optimize import minimize

from utils import fitlib as FL

from .common import (
    REGULARIZATION,
    SEED_FILE,
    fit_bounds,
    load_parameters,
    output_parameters,
    save_parameters,
)


def main():
    disallow = sys.argv[1] == "A"
    gates = sys.argv[2]
    tag = sys.argv[3]
    cfg = FL.Cfg(disallow, gates)
    lo, hi = fit_bounds()
    f = lambda x: FL.total_loss(np.clip(x, lo, hi), cfg, reg=REGULARIZATION)
    resume = output_parameters(f"pattern_parameters_{tag}.json")
    th0 = load_parameters(resume) if resume.exists() else load_parameters(SEED_FILE)
    th0 = np.clip(th0, lo, hi)
    best, bl = th0, f(th0)
    print("start", bl, flush=True)
    rng = np.random.default_rng(0)
    t0 = time.time()
    for it in range(6):
        start = best if it == 0 else np.clip(best + rng.normal(0, 0.05, len(best)) * (hi - lo), lo, hi)
        r = minimize(f, start, method="Powell", bounds=list(zip(lo, hi)), options=dict(maxiter=4000, xtol=1e-3, ftol=1e-7))
        if r.fun < bl:
            best, bl = np.clip(r.x, lo, hi), r.fun
        l, det = FL.total_loss(best, cfg, reg=REGULARIZATION, return_detail=True)
        print(f"it {it} loss {bl:.4f} fails {sum(not d[1] for d in det)}/{len(det)}  t={time.time()-t0:.0f}s", flush=True)
        save_parameters(best, output_parameters(f"pattern_parameters_{tag}.json"))
        if all(d[1] for d in det) and it >= 1:
            break
    for r_, ok, lo_, txt in det:
        if not ok: print("FAIL", r_.id, txt)


if __name__ == "__main__":
    main()
