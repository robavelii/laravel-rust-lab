# Benchmarks

Scenarios S0–S8 are defined in [../PLAN.md](../PLAN.md#scenarios). The endpoints every
contender implements are in [CONTRACT.md](CONTRACT.md).

```
bench/
├── CONTRACT.md              endpoint contract shared by Podium and the twins
├── compose.yaml             Podium release container (127.0.0.1:58100, 1 CPU / 4 GB)
├── docker/                  podium.Dockerfile (+ .dockerignore) and its entrypoint
├── k6/                      s1-ping, s2-program, s3-mixed, s7-steady, ramp (+ lib.js)
├── scripts/
│   ├── run.sh               run one scenario against one target, save results + CPU/RSS
│   ├── make-token.sh        insert a bearer token for a seeded user, print it
│   ├── best-window.py       best 10 s window from k6 JSON output (Laravel's method)
│   └── sample-stats.py      1 s CPU / memory samples of a container (used by run.sh)
├── s0/                      S0: Laravel's own benchmark apps, see s0/README.md
└── results/                 git-ignored raw output, one folder per day
```

## Before a real run

PLAN.md's fairness rules, in short: stop the ETBC and Milo stacks (and anything else heavy),
one CPU and 4 GB per app container, release builds, the same DB pool size (20) everywhere,
a warm-up, then 3 runs per scenario, median reported. Record versions and commands in
`RESULTS.md`.

## Podium container

```bash
make up            # lrlab infra: Postgres on 55432 (network lrlab_default)
make bench-up      # creates DB podium_bench if missing, builds, migrates, starts :58100
```

The image (`lrlab/podium-bench:local`) is a two-stage build of `app/`: `rust:1.100.1-slim-trixie`
builds `cargo build --release --locked` with thin LTO and one codegen unit (the same release
profile as Laravel's benchmark app, set by env so `app/` stays untouched), and the stripped `app`
binary runs on `debian:trixie-20261123-slim` with `tini`. At runtime the binary needs only
`resources/views` and `public/` (copied) and a writable `storage/`; migrations and the
framework's views are embedded. `APP_KEY` comes from `PODIUM_APP_KEY` or is generated per
start (bearer tokens are SHA-256 hashes and don't depend on it).

The Vite frontend is **not** built into the image: the benchmarks only hit `/api/*`, and building
it would need Node in the image for no benchmark value. The welcome page (`/`) therefore has no
asset manifest in the container.

Seed it (the container migrates on start; seeding is explicit):

```bash
docker exec lrbench-podium app db:seed            # small set: rustconf-addis, speaker@example.com
docker exec lrbench-podium app db:seed bench      # + 10k users, 100k talks, ~400k reviews (~2 min)
```

`PODIUM_DB=other make bench-up` uses another database. Rebuild after app changes with
`docker compose -f bench/compose.yaml build podium`; time a cold build (S8) with `--no-cache`.

## Run a scenario

```bash
TOKEN=$(bench/scripts/make-token.sh)                       # speaker@example.com in podium_bench
SLUG=rustconf-addis

bench/scripts/run.sh podium s1                             # ping, RATE=500 for 60s
SLUG=$SLUG RATE=200 bench/scripts/run.sh podium s2         # random programme pages
TOKEN=$TOKEN SLUG=$SLUG bench/scripts/run.sh podium s3     # 70% reads, 20% creates, 10% 422s
SLUG=$SLUG bench/scripts/run.sh podium s7                  # 50 RPS for 5 min
SLUG=$SLUG ENDPOINT=program bench/scripts/run.sh podium ramp   # 1 -> 2,000 RPS over 20 min

python3 bench/scripts/best-window.py bench/results/<date>/podium-ramp-program.samples.json.gz
python3 bench/scripts/best-window.py --mode steady bench/results/<date>/podium-s7.samples.json.gz
```

Targets: `podium` (:58100), `php` (:58101, the Laravel PHP twin under compose project `lrtwins`),
`axum` (:58102), `s0-rust` (:58110), `s0-php`
(:58111). Scripts read `BASE_URL`, `TOKEN`, `SLUG`, `RATE`, `DURATION` (and `START_RATE`,
`ENDPOINT` for `ramp.js`). Every scenario is open-loop (`constant-arrival-rate` or
`ramping-arrival-rate`), with Laravel's 200 preallocated / 1,500 max VUs and 5 s timeouts, so a
slow server shows up as latency and dropped iterations instead of a lower offered rate.
Every request sends `Accept-Encoding: identity` and checks the response is uncompressed, so no
contender spends CPU on compression. `run.sh` samples the container named for the target, or
whichever running container publishes the target's port (override with `TARGET_CONTAINER`).
For S0 the edge proxy, not the app, compresses (Laravel's script requires gzip).

Each run writes to `bench/results/<YYYY-MM-DD>/`:
`<target>-<scenario>.json` (k6 summary), `.samples.json.gz` (raw points for best-window.py),
`.stats.csv` (1 s CPU % of one core and memory bytes of the target container), `.txt` (console
summary) and `.meta.txt` (image, limits, args, start/end time).

Any script can also run directly through the pinned k6 image:

    make k6 SCRIPT=bench/k6/s1-ping.js K6_ARGS='-e RATE=10 -e DURATION=5s'

## S0

See [s0/README.md](s0/README.md): `make up-bench && make s0-up`, then
`bench/scripts/run.sh s0-rust ramp` and so on, one app at a time.
