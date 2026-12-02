#!/usr/bin/env bash
# Runs one k6 scenario against one target through `make k6` (grafana/k6:2.4.0,
# host network) and samples the target container's CPU/RSS every second.
#
#   bench/scripts/run.sh <target> <scenario> [extra k6 run flags...]
#
# Targets   podium (58100), php (58101), axum (58102)      -> scenarios s1 s2 s3 s7 ramp
#           s0-rust (58110), s0-php (58111)                  -> scenarios ramp steady (Laravel's script)
# Scenario  s1 = k6/s1-ping.js, s2 = k6/s2-program.js, s3 = k6/s3-mixed.js,
#           s7 = k6/s7-steady.js, ramp = k6/ramp.js (ENDPOINT=program|ping|mixed)
#
# Env passed to k6 when set: BASE_URL TOKEN SLUG RATE DURATION START_RATE ENDPOINT
# (S0 only: S0_DURATION S0_START_RPS S0_END_RPS). TARGET_CONTAINER overrides the
# container that gets sampled.
#
# Output in bench/results/<YYYY-MM-DD>/:
#   <target>-<scenario>.json             k6 end-of-test summary (--summary-export)
#   <target>-<scenario>.samples.json.gz  raw k6 points (input for best-window.py)
#   <target>-<scenario>.stats.csv        1 s CPU / memory samples of the target container
#   <target>-<scenario>.txt              k6 console summary
#   <target>-<scenario>.meta.txt         what ran, where, when
set -euo pipefail

if [ "$#" -lt 2 ]; then
    sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
fi

target=$1
scenario=$2
shift 2

bench_dir=$(cd "$(dirname "$0")/.." && pwd)
repo_dir=$(cd "$bench_dir/.." && pwd)

case "$target" in
    podium)  url=http://127.0.0.1:58100; container=lrbench-podium ;;
    php)     url=http://127.0.0.1:58101; container=lrbench-laravel-php ;;
    axum)    url=http://127.0.0.1:58102; container=lrbench-axum ;;
    s0-rust) url=http://127.0.0.1:58110; container=lrs0-laravel-rust ;;
    s0-php)  url=http://127.0.0.1:58111; container=lrs0-laravel-php ;;
    *) echo "unknown target: $target" >&2; exit 2 ;;
esac
url=${BASE_URL:-$url}
if [ -n "${TARGET_CONTAINER:-}" ]; then
    container=$TARGET_CONTAINER
elif ! docker inspect "$container" > /dev/null 2>&1; then
    # Twins run under their own compose project (e.g. lrtwins): find whoever publishes the port.
    port=${url##*:}
    found=$(docker ps --filter "publish=${port%%/*}" --format '{{.Names}}' | head -1)
    [ -n "$found" ] && container=$found
fi

case "$target:$scenario" in
    s0-*:ramp|s0-*:steady) script=bench/s0/upstream/k6/benchmark.local.js ;;
    s0-*:*) echo "S0 targets take ramp or steady" >&2; exit 2 ;;
    *:s1) script=bench/k6/s1-ping.js ;;
    *:s2) script=bench/k6/s2-program.js ;;
    *:s3) script=bench/k6/s3-mixed.js ;;
    *:s7) script=bench/k6/s7-steady.js ;;
    *:ramp) script=bench/k6/ramp.js ;;
    *) echo "unknown scenario: $scenario" >&2; exit 2 ;;
esac
if [ ! -f "$repo_dir/$script" ]; then
    echo "missing $script (for S0 run bench/s0/fetch.sh first)" >&2
    exit 1
fi

day=$(date -u +%F)
out_dir=$bench_dir/results/$day
mkdir -p "$out_dir"
name=$target-$scenario
if [ "$scenario" = ramp ] && [ -n "${ENDPOINT:-}" ]; then
    name=$name-$ENDPOINT
fi
rel=results/$day/$name   # path as seen inside the k6 container (/bench/...)

k6_args=(-e "BASE_URL=$url")
docker_args="-u $(id -u):$(id -g)"
k6_image=grafana/k6:2.4.0
if [[ $target == s0-* ]]; then
    # Mirror Laravel's k6/run.sh: k6 v2.3.0, fresh config, full summary, HTML report.
    k6_image=grafana/k6:2.3.0
    docker_args+=" -e K6_WEB_DASHBOARD=true -e K6_WEB_DASHBOARD_PORT=-1 -e K6_WEB_DASHBOARD_PERIOD=1s"
    docker_args+=" -e K6_WEB_DASHBOARD_EXPORT=/bench/$rel.report.html"
    k6_args+=(--include-system-env-vars=false --summary-mode full
        --summary-trend-stats 'avg,min,med,max,p(50),p(90),p(95),p(99),p(99.9)'
        -e "PROFILE=$scenario")
    for var in S0_DURATION S0_START_RPS S0_END_RPS; do
        [ -n "${!var:-}" ] && k6_args+=(-e "$var=${!var}")
    done
else
    for var in TOKEN SLUG RATE DURATION START_RATE ENDPOINT; do
        [ -n "${!var:-}" ] && k6_args+=(-e "$var=${!var}")
    done
fi
k6_args+=(--summary-export "/bench/$rel.json" --out "json=/bench/$rel.samples.json.gz" "$@")

{
    echo "target: $target ($url), container: $container"
    echo "scenario: $scenario, script: $script"
    echo "start_utc: $(date -u +%Y-%m-%dT%H:%M:%S.%3NZ)"
    echo "git: $(git -C "$repo_dir" rev-parse HEAD 2>/dev/null || echo unknown)"
    echo "image: $(docker inspect -f '{{.Config.Image}} {{.Image}}' "$container" 2>/dev/null || echo 'not running')"
    echo "limits: $(docker inspect -f 'NanoCpus={{.HostConfig.NanoCpus}} Memory={{.HostConfig.Memory}}' "$container" 2>/dev/null || echo unknown)"
    echo "k6 image: $k6_image"
    echo "k6 args: ${k6_args[*]//TOKEN=*/TOKEN=<redacted>}"
} > "$out_dir/$name.meta.txt"

sampler=
if docker inspect "$container" > /dev/null 2>&1; then
    python3 "$bench_dir/scripts/sample-stats.py" "$container" > "$out_dir/$name.stats.csv" &
    sampler=$!
else
    echo "warning: container $container not found; no resource samples" >&2
fi

status=0
# Quote each arg for make; it re-splits K6_ARGS with the shell.
printf -v quoted '%q ' "${k6_args[@]}"
make --no-print-directory -C "$repo_dir" k6 SCRIPT="$script" K6_ARGS="$quoted" \
    K6_DOCKER_ARGS="$docker_args" K6_IMAGE="$k6_image" 2>&1 | tee "$out_dir/$name.txt" || status=$?  # pipefail: make's status

if [ -n "$sampler" ]; then
    kill -TERM "$sampler" 2>/dev/null || true
    wait "$sampler" 2>/dev/null || true
fi
echo "end_utc: $(date -u +%Y-%m-%dT%H:%M:%S.%3NZ)" >> "$out_dir/$name.meta.txt"
echo "results: $out_dir/$name.*"
exit "$status"
