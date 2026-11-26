import os
import sys
import time

import numpy as np
from scipy.optimize import differential_evolution

from utils import fitlib as FL

from .common import (
    REGULARIZATION,
    fit_bounds,
    input_parameters,
    load_parameters,
    output_parameters,
    save_parameters,
)


def main():
    tag = sys.argv[1] if len(sys.argv) > 1 else "Aall"
    maxiter = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    cfg = FL.Cfg(True, "all")
    lo, hi = fit_bounds()
    parameters0 = np.clip(load_parameters(input_parameters(f"pattern_parameters_{tag}.json")), lo, hi)
    free = [i for i in range(len(lo)) if hi[i] > lo[i]]

    def f(x):
        t = parameters0.copy()
        t[free] = x
        return FL.total_loss(t, cfg, reg=REGULARIZATION)

    best = f(parameters0[free])
    print("start", best, flush=True)
    seed = int(os.environ.get("SEED", "1"))
    rng = np.random.default_rng(seed)
    span = (hi - lo)[free]
    pop = np.clip(parameters0[free] + rng.normal(0, 0.04, (len(free) * 6, len(free))) * span, lo[free], hi[free])
    pop[0] = parameters0[free]
    t0 = time.time()
    res = differential_evolution(f, list(zip(lo[free], hi[free])), init=pop, maxiter=maxiter, tol=1e-9,
                                 mutation=(0.3, 0.8), recombination=0.8, seed=seed, polish=False, workers=2,
                                 updating="deferred")
    t = parameters0.copy()
    t[free] = res.x
    _, det = FL.total_loss(t, cfg, reg=REGULARIZATION, return_detail=True)
    print("DE", res.fun, "fails", sum(not d[1] for d in det), "t", round(time.time() - t0), flush=True)
    if res.fun < best:
        save_parameters(t, output_parameters(f"pattern_parameters_{tag}.json"))
        print("saved", flush=True)
    for r_, ok, l_, txt in det:
        if not ok:
            print("FAIL", r_.id, txt)


if __name__ == "__main__":
    main()
