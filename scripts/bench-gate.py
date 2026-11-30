#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Fails when a benchmark is confidently slower than its baseline.

Run `cargo bench ... -- --save-baseline main` on the base commit, then
`cargo bench ... -- --baseline main` on the change; criterion writes each
benchmark's relative change to target/criterion/<group>/<bench>/change/.
A benchmark fails the gate when even the lower bound of the 95%
confidence interval of its mean change is above the threshold, so noise
alone does not fail a pull request.

Usage: scripts/bench-gate.py [criterion-dir] [threshold]
"""

import json
import sys
from pathlib import Path


def main() -> int:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "target/criterion")
    threshold = float(sys.argv[2]) if len(sys.argv) > 2 else 0.10
    changes = sorted(root.glob("*/*/change/estimates.json"))
    if not changes:
        print(f"no criterion comparisons under {root}; run with --baseline first")
        return 2
    failed = []
    for path in changes:
        mean = json.loads(path.read_text())["mean"]
        low = mean["confidence_interval"]["lower_bound"]
        name = "/".join(path.parts[-4:-2])
        verdict = "SLOWER" if low > threshold else "ok"
        print(f"{verdict:6} {name}: {mean['point_estimate']:+.1%} (95% CI from {low:+.1%})")
        if low > threshold:
            failed.append(name)
    if failed:
        print(f"{len(failed)} benchmark(s) more than {threshold:.0%} slower: {', '.join(failed)}")
        return 1
    print(f"no benchmark is more than {threshold:.0%} slower")
    return 0


if __name__ == "__main__":
    sys.exit(main())
