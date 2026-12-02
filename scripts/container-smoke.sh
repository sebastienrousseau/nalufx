#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0

# Smoke test of a nalufx-api container image: it answers on its published
# port, refuses a request without a key, allocates with one, runs as a
# non-root user with no shell, and (if given) carries the expected version.
#
#   scripts/container-smoke.sh <image> [version]
#
# ENGINE picks the container engine (default: docker, else podman).
set -euo pipefail

image="${1:?usage: container-smoke.sh <image> [version]}"
version="${2:-}"
engine="${ENGINE:-$(command -v docker || command -v podman)}"
name="nalufx-smoke-$$"
port=18080
key="smoke-key-$$"
hash="$(printf %s "$key" | sha256sum | cut -d' ' -f1)"
url="http://127.0.0.1:${port}"

fail() { echo "container-smoke: $*" >&2; exit 1; }
cleanup() { "$engine" rm -f "$name" >/dev/null 2>&1 || true; }
trap cleanup EXIT

"$engine" run -d --name "$name" -p "127.0.0.1:${port}:8080" \
  -e NALUFX_API_KEY_SHA256="sha256:${hash}" "$image" >/dev/null

for _ in $(seq 1 40); do
  curl -fs "$url/healthz" >/dev/null && break
  sleep 0.5
done
code="$(curl -s -o /dev/null -w '%{http_code}' "$url/healthz" || true)"
[[ "$code" == 200 ]] || { "$engine" logs "$name" >&2 || true; fail "/healthz returned ${code:-nothing}"; }

body='{"assets":["BONDS","STOCKS"],"returns":[[0.001,0.012],[0.002,-0.010],[-0.001,0.015],[0.001,-0.004],[0.000,0.008]],"method":"min_variance"}'
code="$(curl -s -o /dev/null -w '%{http_code}' -X POST "$url/v1/allocate" \
  -H 'content-type: application/json' -d "$body")"
[[ "$code" == 401 ]] || fail "a request without a key returned $code, not 401"

reply="$(curl -fs -X POST "$url/v1/allocate" -H "authorization: Bearer ${key}" \
  -H 'content-type: application/json' -d "$body")" || fail "an authenticated allocation failed"
python3 -c 'import json,sys; w=json.loads(sys.argv[1])["weights"]; assert len(w)==2 and abs(sum(w)-1)<1e-9, w' "$reply" \
  || fail "unexpected allocation: $reply"

user="$("$engine" inspect "$name" --format '{{.Config.User}}')"
[[ -n "$user" && "$user" != root && "$user" != 0* ]] || fail "runs as '${user:-root}'"
if "$engine" exec "$name" /bin/sh -c true >/dev/null 2>&1; then
  fail "the image has a shell"
fi

if [[ -n "$version" ]]; then
  label="$("$engine" image inspect "$image" --format '{{index .Config.Labels "org.opencontainers.image.version"}}')"
  [[ "$label" == "$version" ]] || fail "version label is '$label', not '$version'"
fi

echo "container-smoke: $image ok (user $user${version:+, version $version})"
