#!/usr/bin/env bash
# Fetches Laravel's benchmark repository at a pinned commit into bench/s0/upstream/
# (git-ignored), then writes benchmark.local.js next to their k6 script.
#
# benchmark.local.js is their benchmark.js with exactly one change: the load profile
# (start RPS, end RPS, duration) can be overridden with S0_START_RPS, S0_END_RPS and
# S0_DURATION. Without those env vars it behaves byte-for-byte like the original.
# Nothing from the upstream repository is committed here: it has no licence file.
set -euo pipefail

REPO=https://github.com/laravel/laravel-framework-benchmarking-2026
SHA=c506879610e97635bfc5c197125fce49c95023a2   # 2026-11-24, "Add framework benchmark applications and k6 workloads"

here=$(cd "$(dirname "$0")" && pwd)
dest=$here/upstream

if [ ! -d "$dest/.git" ]; then
    git clone --quiet "$REPO" "$dest"
fi
git -C "$dest" fetch --quiet origin "$SHA" 2>/dev/null || git -C "$dest" fetch --quiet origin
git -C "$dest" -c advice.detachedHead=false checkout --quiet "$SHA"
echo "upstream at $(git -C "$dest" rev-parse HEAD)"

python3 -I - "$dest/k6/benchmark.js" "$dest/k6/benchmark.local.js" <<'PY'
import sys
source, target = sys.argv[1], sys.argv[2]
text = open(source).read()
anchor = "const { startRps, endRps, duration } = profiles[profile];"
if text.count(anchor) != 1:
    sys.exit("benchmark.js changed upstream: profile anchor not found")
patched = text.replace(anchor, """// lrlab: optional overrides for a scaled-down or smoke run (bench/s0/fetch.sh).
const chosen = profiles[profile];
const startRps = Number(__ENV.S0_START_RPS || chosen.startRps);
const endRps = Number(__ENV.S0_END_RPS || chosen.endRps);
const duration = __ENV.S0_DURATION || chosen.duration;""")
open(target, "w").write(patched)
print("wrote", target)
PY
