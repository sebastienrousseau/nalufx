#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0

"""Checks that the documents a user installs from name the current version.

    scripts/check-versions.py

No NaluFX version written in these documents (`v0.0.22`,
`nalufx-engine = "0.0.22"`, `nalufx-api:0.0.22`, ...) may be older than
the workspace version in Cargo.toml, so a release that forgets to bump an
install line fails CI. A later version, such as the 0.1.0 milestone the
stability policy names, is allowed. The CHANGELOG, which records every
version, is not checked.
"""

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
FILES = [
    "README.md",
    "docs/src/quick-start.md",
    "docs/packaging.md",
    "nalufx-engine/README.md",
]
# A NaluFX version: 0.x.y, optionally after a `v`, not part of a longer number.
VERSION = re.compile(r"(?<![\w.])v?(0\.\d+\.\d+)(?![\w.]*\d)")


def parts(version: str) -> tuple[int, ...]:
    """`0.0.22` as `(0, 0, 22)`, for comparison."""
    return tuple(int(n) for n in version.split("."))


def main() -> int:
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    expected = manifest["workspace"]["package"]["version"]
    current = parts(expected)
    stale = []
    for name in FILES:
        for number, line in enumerate((ROOT / name).read_text(encoding="utf-8").splitlines(), 1):
            for match in VERSION.finditer(line):
                if parts(match.group(1)) < current:
                    stale.append(f"{name}:{number}: {match.group(0)} (expected {expected})")
    for entry in stale:
        print(entry, file=sys.stderr)
    if stale:
        print(f"check-versions: {len(stale)} stale version(s)", file=sys.stderr)
        return 1
    print(f"check-versions: no install line is older than {expected}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
