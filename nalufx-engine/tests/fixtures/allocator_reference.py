#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Independent reference weights for every NaluFX allocator.

Writes allocator_reference.json, which tests/reference.rs compares the
engine against. Nothing here shares an algorithm with the Rust code:

- min_variance and mean_variance: the exact optimum of the quadratic
  programme, found by enumerating which bounds are active and solving
  the KKT system for each (the engine uses clarabel's interior point).
- the projection onto the bounds, which risk parity and HRP use when a
  bound binds: the same KKT enumeration with P = I (the engine bisects
  on a shift).
- risk_parity: cyclical coordinate descent (Griveau-Billion, Richard and
  Roncalli, 2013), each coordinate solved in closed form (the engine uses
  Newton's method on Spinu's convex form).
- hrp: López de Prado's procedure as published (2016): scipy's single
  linkage on the Euclidean distance between correlation-distance rows,
  scipy's leaf order, then recursive bisection.

The returns come from the 64-bit LCG the Rust tests use, whose values are
exact dyadic fractions, so both sides build them bit for bit. Covariances
are sample covariances (ddof = 1), the engine's `Sample` estimator; the
Ledoit-Wolf estimator has its own reference (ledoit_wolf_reference.py).

Usage (from this directory):
  uv run --no-project --with numpy==2.5.5 --with scipy==1.18.1 \
    python allocator_reference.py > allocator_reference.json
"""

import itertools
import json

import numpy as np
import scipy
import scipy.cluster.hierarchy as sch
from scipy.spatial.distance import pdist

MASK = (1 << 64) - 1


def lcg(seed):
    state = seed

    def uniform():
        nonlocal state
        state = (state * 6364136223846793005 + 1442695040888963407) & MASK
        return (state >> 11) / float(1 << 53) - 0.5

    return uniform


def one_factor_50x5():
    """The matrix of ledoit_wolf_reference.py."""
    uniform = lcg(20261127)
    rows = []
    for _ in range(50):
        market = uniform()
        rows.append([0.02 * (0.3 + 0.3 * j) * market + 0.01 * uniform() for j in range(5)])
    return np.array(rows)


def synthetic(assets, days):
    """tests/support/mod.rs::synthetic, operation for operation."""
    uniform = lcg(20261127)
    rows = []
    for _ in range(days):
        market = 0.02 * uniform()
        rows.append(
            [0.0003 + (0.2 + 1.2 * j / assets) * market + 0.02 * uniform() for j in range(assets)]
        )
    return np.array(rows)


def bounded_qp(p, q, lo, hi):
    """argmin 0.5 w'Pw + q'w subject to sum(w) = 1 and lo <= w <= hi.

    For each split of the assets into at-floor, at-cap and free, solves
    the KKT equalities and keeps the split whose solution is feasible and
    whose bound multipliers have the right sign. P is positive definite,
    so exactly one split qualifies (up to degenerate ties, which agree).
    """
    n = len(q)
    tol = 1e-12
    for state in itertools.product((0, 1, 2), repeat=n):  # 0 free, 1 floor, 2 cap
        fixed = {i: (lo if s == 1 else hi) for i, s in enumerate(state) if s}
        free = [i for i in range(n) if i not in fixed]
        if not free:
            w = np.array([fixed[i] for i in range(n)])
            if abs(w.sum() - 1.0) > tol:
                continue
            nu = None
        else:
            k = len(free)
            a = np.zeros((k + 1, k + 1))
            b = np.zeros(k + 1)
            a[:k, :k] = p[np.ix_(free, free)]
            a[:k, k] = 1.0
            a[k, :k] = 1.0
            fixed_w = np.zeros(n)
            for i, v in fixed.items():
                fixed_w[i] = v
            b[:k] = -q[free] - p[free] @ fixed_w
            b[k] = 1.0 - fixed_w.sum()
            x = np.linalg.solve(a, b)
            w = fixed_w.copy()
            w[free] = x[:k]
            nu = x[k]
            if np.any(w[free] < lo - tol) or np.any(w[free] > hi + tol):
                continue
        g = p @ w + q
        if nu is None:
            # Every weight is at a bound: some multiplier must separate
            # the floors' gradients (>= nu) from the caps' (<= nu).
            floors = [g[i] for i in fixed if state[i] == 1]
            caps = [g[i] for i in fixed if state[i] == 2]
            if floors and caps and min(floors) < max(caps) - tol:
                continue
            return w
        ok = all(
            (g[i] + nu >= -tol) if state[i] == 1 else (g[i] + nu <= tol) for i in fixed
        )
        if ok:
            return w
    raise RuntimeError("no KKT point found")


def project(w, lo, hi):
    n = len(w)
    return bounded_qp(np.eye(n), -np.asarray(w), lo, hi)


def bounded(raw, lo, hi):
    raw = np.asarray(raw)
    if np.any(raw > hi) or np.any(raw < lo):
        return project(raw, lo, hi), True
    return raw, False


def risk_parity_ccd(s):
    """Equal risk contributions by cyclical coordinate descent: each x_i
    solves s_ii x_i^2 + c_i x_i - 1/n = 0 with c_i = sum_{j != i} s_ij x_j."""
    n = s.shape[0]
    b = 1.0 / n
    x = 1.0 / np.sqrt(np.diag(s))
    for _ in range(100_000):
        previous = x.copy()
        for i in range(n):
            c = s[i] @ x - s[i, i] * x[i]
            x[i] = (-c + np.sqrt(c * c + 4.0 * s[i, i] * b)) / (2.0 * s[i, i])
        if np.max(np.abs(x - previous) / x) < 1e-15:
            break
    return x / x.sum()


def hrp(s):
    """López de Prado (2016), 'Building diversified portfolios that
    outperform out of sample', with scipy doing the clustering."""
    sd = np.sqrt(np.diag(s))
    corr = np.clip(s / np.outer(sd, sd), -1.0, 1.0)
    dist = np.sqrt(0.5 * (1.0 - corr))
    link = sch.linkage(pdist(dist, metric="euclidean"), method="single")
    order = [int(i) for i in sch.leaves_list(link)]
    w = np.ones(len(order))
    clusters = [order]
    while clusters:
        clusters = [
            c[a:b] for c in clusters for a, b in ((0, len(c) // 2), (len(c) // 2, len(c))) if len(c) > 1
        ]
        for left, right in zip(clusters[0::2], clusters[1::2]):
            vl, vr = cluster_variance(s, left), cluster_variance(s, right)
            alpha = 1.0 - vl / (vl + vr)
            w[left] *= alpha
            w[right] *= 1.0 - alpha
    return w, order


def cluster_variance(s, members):
    sub = s[np.ix_(members, members)]
    ivp = 1.0 / np.diag(sub)
    ivp /= ivp.sum()
    return float(ivp @ sub @ ivp)


def case(dataset, returns, lo, hi):
    s = np.cov(returns, rowvar=False, ddof=1)
    mu = returns.mean(axis=0)
    n = s.shape[0]
    out = {}
    out["equal_weight"], _ = bounded(np.full(n, 1.0 / n), lo, hi)
    out["min_variance"] = bounded_qp(s, np.zeros(n), lo, hi)
    out["mean_variance"] = bounded_qp(10.0 * s, -mu, lo, hi)
    out["risk_parity"], rp_projected = bounded(risk_parity_ccd(s), lo, hi)
    raw, order = hrp(s)
    out["hrp"], hrp_projected = bounded(raw, lo, hi)
    return {
        "dataset": dataset,
        "min_weight": lo,
        "max_weight": hi,
        "hrp_leaf_order": order,
        "projected": {"risk_parity": bool(rp_projected), "hrp": bool(hrp_projected)},
        "weights": {k: [float(x) for x in v] for k, v in out.items()},
    }


def main():
    datasets = {"one_factor_50x5": one_factor_50x5(), "synthetic_250x8": synthetic(8, 250)}
    cases = [
        case("one_factor_50x5", datasets["one_factor_50x5"], 0.0, 1.0),
        case("one_factor_50x5", datasets["one_factor_50x5"], 0.0, 0.3),
        case("synthetic_250x8", datasets["synthetic_250x8"], 0.0, 1.0),
        case("synthetic_250x8", datasets["synthetic_250x8"], 0.05, 0.2),
    ]
    doc = {
        "generator": "nalufx-engine/tests/fixtures/allocator_reference.py",
        "numpy": np.__version__,
        "scipy": scipy.__version__,
        "estimator": "sample",
        "mean_variance_risk_aversion": 10.0,
        "first_values": {k: float(v[0, 0]) for k, v in datasets.items()},
        "cases": cases,
    }
    print(json.dumps(doc, indent=2))


if __name__ == "__main__":
    main()
