#!/usr/bin/env bash
# Runs the whole benchmark campaign, one contender at a time (the others stopped):
#
#   S1  GET /api/ping          oha closed loop, 64 connections, 30 s, x3   (framework floor, max RPS)
#   S2  GET .../program        oha closed loop, 64 connections, 30 s, x3   (realistic read, max RPS)
#   S3  70/20/10 mix           k6 open loop at S3_RATE for 60 s, x3        (auth reads + validated writes)
#   S7  50 RPS for 5 min       k6, once                                    (CPU / RAM headroom)
#   RAMP program 1 -> 2000 RPS k6 over RAMP_DURATION, once                 (Laravel's best-10 s-window method)
#   S0  Laravel's own apps, their k6 script, 1 -> 2000 RPS over RAMP_DURATION
#
#   bench/scripts/campaign.sh [contender...]     default: podium php axum s0
#
# Results land in bench/results/<date>/ (run.sh files plus oha JSON + stats CSVs).
set -euo pipefail
cd "$(dirname "$0")/../.."

SLUG=${SLUG:-ad-a-quo}
S3_RATE=${S3_RATE:-100}
RAMP_DURATION=${RAMP_DURATION:-10m}
RUNS=${RUNS:-3}
OHA=${OHA:-$HOME/.cargo/bin/oha}
day=$(date -u +%F)
out=bench/results/$day
mkdir -p "$out"

log() { echo "[$(date -u +%H:%M:%S)] $*" | tee -a "$out/campaign.log"; }

stop_all() {
    docker compose -f bench/compose.yaml down >/dev/null 2>&1 || true
    docker compose -f twins/compose.yaml down >/dev/null 2>&1 || true
    docker compose -f bench/s0/compose.yaml down >/dev/null 2>&1 || true
}

start() {
    stop_all
    case "$1" in
        podium) PODIUM_DB=podium docker compose -f bench/compose.yaml up -d --wait >/dev/null ;;
        php)    docker compose -f twins/compose.yaml up -d --wait laravel-php >/dev/null ;;
        axum)   docker compose -f twins/compose.yaml up -d --wait axum >/dev/null ;;
    esac
}

container_of() {
    docker ps --filter "publish=$1" --format '{{.Names}}' | head -1
}

# oha closed-loop run with 1 s resource samples of the container.
oha_run() {
    local name=$1 port=$2 url=$3 container
    container=$(container_of "$port")
    python3 bench/scripts/sample-stats.py "$container" > "$out/$name.stats.csv" &
    local sampler=$!
    "$OHA" -z 30s -c 64 --no-tui --output-format json -H 'accept-encoding: identity' "$url" > "$out/$name.oha.json"
    kill -TERM "$sampler"; wait "$sampler" 2>/dev/null || true
    python3 -c "import json,sys; d=json.load(open('$out/$name.oha.json')); s=d['summary']; p=d['latencyPercentiles']; c=d.get('statusCodeDistribution',{}); bad=sum(v for k,v in c.items() if not k.startswith('2')); print(f\"$name: {s['requestsPerSec']:.0f} rps, success {s['successRate']*100:.2f}%, p50 {p['p50']*1000:.1f} ms, p99 {p['p99']*1000:.1f} ms\" + (f\"  !! {bad} non-2xx responses {c}\" if bad else ''))" | tee -a "$out/campaign.log"
}

# Keeps each repeat of a run.sh scenario instead of overwriting it.
keep() {
    local base=$1 suffix=$2 f
    for f in "$out/$base".*; do mv "$f" "${f/$base./$base-$suffix.}"; done
}

contender() {
    local target=$1 port
    case "$target" in podium) port=58100 ;; php) port=58101 ;; axum) port=58102 ;; esac
    local base=http://127.0.0.1:$port

    log "== $target: starting"
    start "$target"
    local token
    token=$(PODIUM_DB=podium bench/scripts/make-token.sh)

    # oha counts any completed request as a success, so check the programme really answers 200...
    local code
    code=$(curl -s -o /dev/null -w '%{http_code}' -H 'accept-encoding: identity' "$base/api/v1/conferences/$SLUG/program?page=3")
    if [ "$code" != 200 ]; then
        log "$target: programme for $SLUG answered $code, not 200; is PODIUM_DB/SLUG right? skipping"
        return 1
    fi

    log "$target: warm-up"
    "$OHA" -z 15s -c 32 --no-tui -H 'accept-encoding: identity' "$base/api/v1/conferences/$SLUG/program?page=2" >/dev/null

    for run in $(seq "$RUNS"); do oha_run "$target-s1-run$run" "$port" "$base/api/ping"; done
    for run in $(seq "$RUNS"); do oha_run "$target-s2-run$run" "$port" "$base/api/v1/conferences/$SLUG/program?page=3"; done

    for run in $(seq "$RUNS"); do
        log "$target: s3 run $run at $S3_RATE rps"
        TOKEN=$token SLUG=$SLUG RATE=$S3_RATE DURATION=60s bench/scripts/run.sh "$target" s3 > /dev/null || log "$target s3 run $run: k6 thresholds failed (kept)"
        keep "$target-s3" "run$run"
    done

    log "$target: s7 steady 50 rps, 5 min"
    SLUG=$SLUG bench/scripts/run.sh "$target" s7 > /dev/null || log "$target s7: k6 thresholds failed (kept)"

    log "$target: ramp program 1 -> 2000 rps over $RAMP_DURATION"
    SLUG=$SLUG ENDPOINT=program RATE=2000 DURATION=$RAMP_DURATION bench/scripts/run.sh "$target" ramp > /dev/null || log "$target ramp: k6 thresholds failed (kept)"
    python3 bench/scripts/best-window.py "$out/$target-ramp-program.samples.json.gz" | tee -a "$out/campaign.log"

    # S3 created draft talks; remove them so every contender sees the same data...
    docker exec lrlab-postgres-1 psql -U podium -d podium -qtAc \
        "DELETE FROM talks t USING users u WHERE t.speaker_id = u.id AND u.email = 'speaker@example.com' AND t.status = 'draft' AND t.created_at > now() - interval '3 hours'" > /dev/null
}

s0() {
    log "== s0: starting Laravel's own apps"
    stop_all
    make --no-print-directory s0-up > /dev/null
    for target in s0-rust s0-php; do
        log "s0: $target ramp 1 -> 2000 rps over $RAMP_DURATION"
        S0_DURATION=$RAMP_DURATION bench/scripts/run.sh "$target" ramp > /dev/null || log "$target: k6 thresholds failed (kept)"
        python3 bench/scripts/best-window.py "$out/$target-ramp.samples.json.gz" | tee -a "$out/campaign.log"
    done
    make --no-print-directory s0-down > /dev/null
    docker stop lrlab-mysql-1 > /dev/null
}

log "campaign start: $* (slug $SLUG, s3 rate $S3_RATE, ramp $RAMP_DURATION, runs $RUNS)"
for c in "${@:-podium php axum s0}"; do
    for one in $c; do
        if [ "$one" = s0 ]; then s0; else contender "$one"; fi
    done
done
stop_all
log "campaign done"
