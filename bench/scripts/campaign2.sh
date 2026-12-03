#!/usr/bin/env bash
# Second campaign, after Phase 3. Podium only (the twins don't implement these features):
#
#   S2  re-run of the programme read (closed loop x3 + Laravel's ramp), now that the
#       programme reads the public_voting flag on every request (FINDINGS #28)
#   S4  cache-hit read: the leaderboard, cached in Valkey vs the database cache store (x3 each)
#   S5  queue throughput: 50k no-op jobs, database vs redis driver, 1 vs 4 workers
#   S6  WebSocket fan-out: 1k and 5k clients on Reverb, one timestamped message per second
#
#   bench/scripts/campaign2.sh [s2 s4 s5 s6]
set -euo pipefail
cd "$(dirname "$0")/../.."

SLUG=${SLUG:-ad-a-quo}
RUNS=${RUNS:-3}
JOBS=${JOBS:-50000}
RAMP_DURATION=${RAMP_DURATION:-10m}
OHA=${OHA:-$HOME/.cargo/bin/oha}
out=bench/results/$(date -u +%F)-phase3
mkdir -p "$out"
base=http://127.0.0.1:58100
compose() { docker compose -f bench/compose.yaml "$@"; }

log() { echo "[$(date -u +%H:%M:%S)] $*" | tee -a "$out/campaign.log"; }

stop_all() {
    compose --profile ws down >/dev/null 2>&1 || true
    docker compose -f twins/compose.yaml down >/dev/null 2>&1 || true
    docker compose -f bench/s0/compose.yaml down >/dev/null 2>&1 || true
}

podium() {   # podium [ENV=VALUE...]: (re)start the Podium container with these env overrides
    compose --profile ws down >/dev/null 2>&1 || true
    env PODIUM_DB=podium "$@" docker compose -f bench/compose.yaml up -d --wait podium >/dev/null
}

oha_run() {
    local name=$1 url=$2; shift 2
    python3 bench/scripts/sample-stats.py lrbench-podium > "$out/$name.stats.csv" &
    local sampler=$!
    "$OHA" -z 30s -c 64 --no-tui --output-format json -H 'accept-encoding: identity' "$@" "$url" > "$out/$name.oha.json"
    kill -TERM "$sampler"; wait "$sampler" 2>/dev/null || true
    python3 -c "import json; d=json.load(open('$out/$name.oha.json')); s=d['summary']; p=d['latencyPercentiles']; c=d.get('statusCodeDistribution',{}); bad=sum(v for k,v in c.items() if not k.startswith('2')); print(f\"$name: {s['requestsPerSec']:.0f} rps, success {s['successRate']*100:.2f}%, p50 {p['p50']*1000:.1f} ms, p99 {p['p99']*1000:.1f} ms\" + (f\"  !! {bad} non-2xx responses {c}\" if bad else ''))" | tee -a "$out/campaign.log"
}

s2() {
    log "== s2 re-run (programme reads the public_voting flag)"
    podium
    "$OHA" -z 15s -c 32 --no-tui "$base/api/v1/conferences/$SLUG/program?page=2" >/dev/null
    for run in $(seq "$RUNS"); do oha_run "podium-s2-run$run" "$base/api/v1/conferences/$SLUG/program?page=3"; done
    log "s2: ramp program 1 -> 2000 rps over $RAMP_DURATION"
    SLUG=$SLUG ENDPOINT=program RATE=2000 DURATION=$RAMP_DURATION TARGET_CONTAINER=lrbench-podium bench/scripts/run.sh podium ramp > /dev/null || true
    local day; day=$(date -u +%F)
    mv bench/results/$day/podium-ramp-program.* "$out/" 2>/dev/null || true
    python3 bench/scripts/best-window.py "$out/podium-ramp-program.samples.json.gz" | tee -a "$out/campaign.log"
}

s4() {
    local token; token=$(PODIUM_DB=podium bench/scripts/make-token.sh "$(docker exec lrlab-postgres-1 psql -U podium -d podium -tAc "select email from users where role='reviewer' order by id limit 1")")
    for store in redis database; do
        log "== s4 leaderboard, CACHE_STORE=$store"
        podium CACHE_STORE=$store
        curl -s -o /dev/null -w "first (cold) request: %{time_total}s\n" -H "authorization: Bearer $token" "$base/api/v1/conferences/$SLUG/leaderboard" | tee -a "$out/campaign.log"
        for run in $(seq "$RUNS"); do oha_run "podium-s4-$store-run$run" "$base/api/v1/conferences/$SLUG/leaderboard" -H "authorization: Bearer $token"; done
    done
}

s5() {
    podium
    for connection in database redis; do
        for workers in 1 4; do
            log "== s5 $connection, $JOBS jobs, concurrency $workers"
            docker exec lrbench-podium app bench:enqueue --count "$JOBS" --connection "$connection" 2>&1 | tail -1 | tee -a "$out/campaign.log"
            python3 bench/scripts/sample-stats.py lrbench-podium > "$out/podium-s5-$connection-c$workers.stats.csv" &
            local sampler=$! start end
            start=$(date +%s.%N)
            docker exec lrbench-podium app queue:work "$connection" --stop-when-empty --concurrency="$workers" > /dev/null 2>&1
            end=$(date +%s.%N)
            kill -TERM "$sampler"; wait "$sampler" 2>/dev/null || true
            python3 -c "s=$end-$start; print(f'drained $JOBS jobs in {s:.1f}s ({$JOBS/s:.0f} jobs/s)')" | tee -a "$out/campaign.log"
        done
    done
}

s6() {
    for connections in 1000 5000; do
        log "== s6 fan-out, $connections connections"
        podium
        PODIUM_DB=podium compose --profile ws up -d --wait reverb >/dev/null
        python3 bench/scripts/sample-stats.py lrbench-reverb > "$out/reverb-s6-$connections.stats.csv" &
        local sampler=$!
        # Publish once everyone is connected: 60 s ramp, then a minute of ticks inside the 90 s hold...
        ( sleep 70; docker exec lrbench-podium app bench:broadcast --count 60 --interval-ms 1000 > /dev/null 2>&1 ) &
        local publisher=$!
        docker run --rm --network host --ulimit nofile=65536:65536 -u "$(id -u):$(id -g)" -v "$PWD/bench:/bench" grafana/k6:2.4.0 run \
            -e WS_URL=ws://127.0.0.1:58180/app/podium-bench-key -e CONNECTIONS="$connections" -e VUS=50 -e RAMP_S=60 -e HOLD_S=90 \
            --summary-export "/bench/results/$(basename "$out")/reverb-s6-$connections.json" /bench/k6/s6-fanout.js > "$out/reverb-s6-$connections.txt" 2>&1 || true
        wait "$publisher" || true
        kill -TERM "$sampler"; wait "$sampler" 2>/dev/null || true
        python3 - "$out/reverb-s6-$connections.json" "$connections" <<'PY' | tee -a "$out/campaign.log"
import json, sys
m = json.load(open(sys.argv[1]))["metrics"]
lat = m.get("fanout_latency", {})
sub = m.get("ws_subscribed", {}).get("count", 0)
rec = m.get("fanout_received", {}).get("count", 0)
err = m.get("ws_errors", {}).get("count", 0)
n = int(sys.argv[2])
print(f"s6 {n}: subscribed {sub:.0f}/{n}, received {rec:.0f}/{n*60} ({rec/(n*60)*100:.1f}%), errors {err:.0f}, "
      f"latency p50 {lat.get('med', 0):.1f} ms p95 {lat.get('p(95)', 0):.1f} ms max {lat.get('max', 0):.1f} ms")
PY
    done
}

log "campaign2 start: ${*:-s2 s4 s5 s6}"
stop_all
for step in ${@:-s2 s4 s5 s6}; do "$step"; done
stop_all
log "campaign2 done"
