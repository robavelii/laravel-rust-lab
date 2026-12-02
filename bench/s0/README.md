# S0: Laravel's own benchmark, run locally

Scenario S0 reruns Laravel's published benchmark
([laravel/laravel-framework-benchmarking-2026](https://github.com/laravel/laravel-framework-benchmarking-2026),
[blog post](https://laravel.com/blog/laravel-rust-benchmark)) on this machine: their Laravel Rust
chirper app against their Laravel PHP chirper app (Octane + FrankenPHP, 4 workers), on MySQL 8.4
with their dataset (10 authors, 200 chirps), driven by their own k6 script.

The question it answers: does "18×" (1,774 vs 97 RPS) hold up on our hardware?

## Pinned upstream

| | |
|---|---|
| Repository | `https://github.com/laravel/laravel-framework-benchmarking-2026` |
| Commit | `c506879610e97635bfc5c197125fce49c95023a2` (2026-11-24, "Add framework benchmark applications and k6 workloads") |
| Laravel Rust app | `laravel-rust/`, `laravel-rust` crate **0.1.0** (their `Cargo.lock`), Rust 1.99.1 (their `rust-toolchain.toml`), release profile `lto = "thin"`, `codegen-units = 1` |
| Laravel PHP app | `laravel-php/`, Laravel 13.42.0, Octane 2.24.0 (their `composer.lock`) |
| k6 script | `k6/benchmark.js`, which they ran with k6 v2.3.0 |

`fetch.sh` clones that commit into `upstream/`, which is git-ignored. **Nothing from their
repository is committed here**: it has no licence file, so we reference it rather than copy it.
The one generated file, `upstream/k6/benchmark.local.js`, is their script with a single change
(see the deviations below).

## Run it

```bash
make up-bench               # lrlab services plus MySQL 8.4 (127.0.0.1:53306)
make s0-up                  # fetch.sh, build both apps, migrate + seed, start
# or by hand:
bench/s0/fetch.sh
docker compose -f bench/s0/compose.yaml up -d --build --wait
```

| What | URL | Container |
|---|---|---|
| Laravel Rust, through the gzip edge | `http://127.0.0.1:58110` | `lrs0-laravel-rust` (app), `lrs0-edge-rust` |
| Laravel PHP, through the gzip edge | `http://127.0.0.1:58111` | `lrs0-laravel-php` (app), `lrs0-edge-php` |

Each app container migrates and seeds its own database on start (`chirps_rust`, `chirps_php`),
which is exactly their Cloud deploy command: the seed is a migration in both apps.

Check a deployment the way their README does:

```bash
BASE_URL=http://127.0.0.1:58110
curl -fsS -o /dev/null -w '/up HTTP %{http_code}\n' "$BASE_URL/up"
curl -fsS --compressed -H 'Accept: application/json' -H 'Accept-Encoding: gzip' -D - -o /dev/null "$BASE_URL/api/v1/chirps"
docker exec lrlab-mysql-1 mysql -uchirps -pchirps -e 'SELECT COUNT(*) FROM chirps_rust.authors; SELECT COUNT(*) FROM chirps_rust.chirps'
```

Run their two profiles, **one app at a time** (stop the other app and its edge first):

```bash
docker compose -f bench/s0/compose.yaml stop php edge-php
bench/scripts/run.sh s0-rust ramp       # 1 -> 2,000 RPS over 20 min
bench/scripts/run.sh s0-rust steady     # 50 RPS for 5 min
S0_DURATION=10m bench/scripts/run.sh s0-rust ramp   # PLAN.md's scaled-down ramp

python3 bench/scripts/best-window.py bench/results/<date>/s0-rust-ramp.samples.json.gz
python3 bench/scripts/best-window.py --mode steady bench/results/<date>/s0-rust-steady.samples.json.gz
```

`run.sh` uses their k6 flags (`--include-system-env-vars=false`, `--summary-mode full`, their
trend stats, the HTML dashboard export) with the `grafana/k6:2.3.0` image, and samples the app
container's CPU and memory every second into `<target>-<profile>.stats.csv`.
`best-window.py` implements their "Read the results" rules (best full 10 s window with zero HTTP
failures for the ramp; best window with percentiles for steady).

## Deviations from their Laravel Cloud setup

Each line is something that could move the numbers. Report them next to any S0 result.

| # | Their setup | Ours | Likely effect |
|---|---|---|---|
| 1 | Laravel Cloud, Canada Central, `pro.m-1vcpu-4gb` replica per app | Docker on one i7-7700 (4 cores, 2017), `cpus: 1`, `mem_limit: 4g` per app container | Different CPU generation and architecture; ratios matter, absolute RPS doesn't |
| 2 | Load generator on a separate 2 vCPU / 8 GiB Linux **arm64** instance | k6 in Docker (`--network host`) on the **same** machine, no CPU limit | k6 competes with the app, MySQL and edge for the same 4 cores; at high RPS the generator may be the limit. Watch `dropped_iterations` |
| 3 | Each app had a **dedicated MySQL 8.4 Pro 4 GiB cluster**, 5 GiB storage | One shared `mysql:8.4.6` container (lrlab infra, no CPU/memory limit), a separate database per app | Same engine major/minor; different tuning, no network hop between hosts. Running one app at a time avoids contention |
| 4 | Requests travel over the internet/region network through Cloud's edge (Cloudflare, HTTPS, gzip) | Plain HTTP on loopback through a local `nginx:1.31.10-alpine` "edge" container (gzip level 4, keep-alive to the app, no cache), `cpus: 1` | No TLS and far less network latency, so lower latency at low load. The edge is needed because their k6 script **fails setup unless responses are gzip with `Vary: Accept-Encoding`**; neither app compresses by itself. Gzip happens outside the app's CPU budget, as on Cloud |
| 5 | `run.sh` requires an `https://` origin | Our `run.sh` passes `http://127.0.0.1:5811x`; their `benchmark.js` itself accepts HTTP | None beyond #4 |
| 6 | k6 v2.3.0 linux-arm64 binary, `ulimit -n 65536` | `grafana/k6:2.3.0` image (amd64), Docker's default file limit | Same k6 version; check for "too many open files" at high RPS |
| 7 | Ramp profile 1 → 2,000 RPS over **20 min** | Default identical. `S0_START_RPS`, `S0_END_RPS`, `S0_DURATION` can override it (PLAN.md scales to 10 min). This is the only change in `benchmark.local.js` | Shorter ramp = steeper slope; report which one was used |
| 8 | Cloud's native Rust buildpack: `cargo build --release --locked` | Same command in `rust:1.99.1-slim-trixie`; binary copied into `debian:trixie-20261123-slim` and stripped | Stripping only drops symbols; no runtime effect expected |
| 9 | Cloud's native PHP 8.5 runtime with "Use Octane as runtime" | `dunglas/frankenphp:1.14.0-php8.5-trixie` (PHP 8.5.13, FrankenPHP 1.14.0, Caddy 2.11.9) + `pdo_mysql`, `pcntl`, `zip`, `php.ini-production`, OPcache on (PHP 8.5 built-in, default settings) | Cloud's exact PHP/FrankenPHP builds, OPcache/JIT settings and Octane `--max-requests` are not published; we use Octane's defaults (`--max-requests=500`) |
| 10 | Build command runs `config:cache` and `route:cache` at build time | Run at container start (the environment only exists then), before `migrate --force` and `octane:start` | Same caches when serving |
| 11 | Octane started by Cloud | `php artisan octane:start --server=frankenphp --host=0.0.0.0 --port=8000 --workers=$OCTANE_WORKERS` (4) | Should match |
| 12 | Cloud generates `APP_KEY` (PHP); they generated one with `openssl rand` (Rust) | A random key per container start unless `S0_APP_KEY` is set | Neither app encrypts anything on these routes |
| 13 | Cloud injects MySQL settings | PHP: `DB_HOST=mysql`, `DB_DATABASE=chirps_php`, user `chirps`. Rust: `DATABASE_URL=mysql://chirps:chirps@mysql:3306/chirps_rust`, `DB_MAX_CONNECTIONS=20` as theirs | None expected |
| 14 | Cloud's health checks hit `/up` | Docker healthchecks hit `/up` every 2 s | Negligible |
| 15 | CPU/memory read from Cloud's Monitoring charts (dashboard sampling) | cgroup v2 counters of the app container, 1 s samples (`stats.csv`) | Our peaks may be sharper than Cloud's smoothed samples |

Not reproduced: the build-time comparisons (100 Cloud cold builds; the macOS M4 Pro clean and
incremental builds) and the wake-from-sleep test. S8 covers build cost on this machine instead.
