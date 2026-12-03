#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0

"""Checks that README.md keeps the portfolio's README shape.

    scripts/check-readme.py [README]

The shape is the one `README-TEMPLATE.md` in sebastienrousseau/standards
fixes (read at commit 639adcb; REPO-STANDARD.md section 1 and AGENTS.md
section 7.3):

* every level-2 heading is one of the template's, in the template's order;
* the sections every repository must have are all there;
* the badge row has build, version, docs, licence, Scorecard and MSRV;
* no `{{TOKEN}}` from the template is left unfilled.

The template's other sections (ecosystem comparison, benchmarks, ...)
may be left out, but never reordered. Exits 1 and lists each problem.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROJECT = "NaluFX"

# The template's level-2 headings, in order; True marks the required ones.
TEMPLATE = [
    ("Contents", True),
    ("Install", True),
    ("Requirements", True),
    ("Quick Start", True),
    (f"The {PROJECT} ecosystem", False),
    ("Capabilities at a glance", False),
    ("Ecosystem comparison", False),
    ("Benchmarks", False),
    ("Features", False),
    ("Configuration", False),
    ("Examples", False),
    (f"When not to use {PROJECT}", True),
    ("Development", False),
    ("Security", True),
    ("Documentation", True),
    ("Stability guarantees", True),
    ("License", True),
]
# The badge row, by each badge's alt text.
BADGES = ["Build", "Version", "Docs", "License", "OpenSSF Scorecard", "MSRV"]

HEADING = re.compile(r"^## (.+?)\s*$", re.MULTILINE)
FENCE = re.compile(r"^```.*?^```", re.MULTILINE | re.DOTALL)
TOKEN = re.compile(r"\{\{[A-Z0-9_]+\}\}")
ALT = re.compile(r'<img [^>]*alt="([^"]+)"|!\[([^\]]+)\]')


def heading_errors(headings: list[str]) -> list[str]:
    """Unknown, out-of-order and missing level-2 headings."""
    order = [name for name, _ in TEMPLATE]
    errors = [f"heading '## {h}' is not in the template" for h in headings if h not in order]
    known = [h for h in headings if h in order]
    positions = [order.index(h) for h in known]
    for before, after, a, b in zip(known, known[1:], positions, positions[1:]):
        if b <= a:
            errors.append(f"heading '## {after}' comes after '## {before}'; the template puts it before")
    errors += [f"required heading '## {name}' is missing" for name, required in TEMPLATE if required and name not in headings]
    return errors


def badge_errors(text: str) -> list[str]:
    """Badges missing from the top of the README, before Contents."""
    top = text.split("\n## ", 1)[0]
    alts = {a or b for a, b in ALT.findall(top)}
    return [f"badge '{name}' is missing from the badge row" for name in BADGES if name not in alts]


def errors_in(text: str) -> list[str]:
    """Every problem with a README's text."""
    prose = FENCE.sub("", text)
    tokens = sorted(set(TOKEN.findall(text)))
    return (
        heading_errors(HEADING.findall(prose))
        + badge_errors(prose)
        + [f"template token {t} is not filled in" for t in tokens]
    )


def main() -> int:
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "README.md"
    errors = errors_in(path.read_text(encoding="utf-8"))
    for error in errors:
        print(f"{path.name}: {error}", file=sys.stderr)
    if errors:
        print("See README-TEMPLATE.md in sebastienrousseau/standards for the shape.", file=sys.stderr)
        return 1
    print(f"{path.name} keeps the README template's shape")
    return 0


if __name__ == "__main__":
    sys.exit(main())
