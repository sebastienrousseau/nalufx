#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0

# Times the devcontainer from nothing to a passing `make check`: build
# .devcontainer/Containerfile as devcontainer.json does, run its
# postCreateCommand on a fresh checkout mounted at /workspaces/nalufx, then
# `make check`. Fails if any step fails or the whole exceeds the budget.
#
#   scripts/devcontainer-check.sh
#
# ENGINE picks the container engine (default: docker, else podman);
# BUDGET_MINUTES the limit (default 30); RUN_FLAGS extra `run` flags
# (for example `--memory 6g -e CARGO_BUILD_JOBS=4` on a small machine).
# The timings go to standard output and, in GitHub Actions, the job summary.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${ENGINE:-$(command -v docker || command -v podman)}"
budget=$((${BUDGET_MINUTES:-30} * 60))
image="nalufx-devcontainer:check"
read -r -a run_flags <<<"${RUN_FLAGS:-}"

# devcontainer.json is JSON with comments; this reads the one field used.
post_create="$(python3 -I -c '
import json, re, sys
text = re.sub(r"(?m)^\s*//.*$", "", open(sys.argv[1], encoding="utf-8").read())
print(json.loads(text)["postCreateCommand"])
' "$root/.devcontainer/devcontainer.json")"

start=$SECONDS
"$engine" build -f "$root/.devcontainer/Containerfile" -t "$image" "$root"
built=$SECONDS
"$engine" run --rm "${run_flags[@]}" -v "$root:/workspaces/nalufx" -w /workspaces/nalufx \
  "$image" bash -euo pipefail -c "$post_create && make check"
done_at=$SECONDS

build=$((built - start))
check=$((done_at - built))
total=$((done_at - start))
report="$(printf '| Step | Seconds |\n| --- | ---: |\n| Build the image | %d |\n| %s, then make check | %d |\n| Total (budget %d) | %d |\n' \
  "$build" "$post_create" "$check" "$budget" "$total")"
printf '%s\n' "$report"
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  printf '### Devcontainer to a passing make check\n\n%s\n' "$report" >>"$GITHUB_STEP_SUMMARY"
fi
if ((total > budget)); then
  echo "devcontainer-check: ${total}s is over the ${budget}s budget" >&2
  exit 1
fi
echo "devcontainer-check: a passing make check in ${total}s"
