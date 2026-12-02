# Is Laravel Rust really 18× faster? Benchmark report

Run on 2026-12-02 · laravel-rust 0.1.4 · one 4-core desktop · raw data in
[`report/2026-12-02-summary.json`](report/2026-12-02-summary.json)

## Verdict

**The 18× is real, but it describes Laravel's tiny test app, not a typical API.**

- **We reproduced it.** We ran Laravel's own benchmark apps, with their own k6 script, on our hardware. Their Rust app reached **1,701 req/s** and their PHP app **93.3 req/s**: **18.2×**. Laravel published 1,774 vs 97, which is 18.3×.
- **On a realistic API the gap is 2.4–2.7×.** Podium's public programme endpoint runs a paginated query over a 100k-talk dataset with eager-loaded speakers. There, Laravel Rust beats the same endpoint in Laravel PHP (Octane) by **2.4× (closed loop) to 2.7× (Laravel's ramp method)**. Once the database does real work, it becomes the bottleneck for the Rust apps and the framework matters less.
- **Without a database it's 21×.** On a bare JSON endpoint Laravel Rust does about 19,700 req/s against PHP's 942. That's the framework overhead on its own.
- **The lasting wins are resources and latency.** At a steady 50 req/s, Laravel Rust used **6% of a core and 38 MB**, against PHP's **21% and 168 MB**. At 100 req/s of mixed authenticated traffic its p50 was 3.2 ms against PHP's 6.8 ms.
- **The Laravel layer costs something over plain Axum.** Axum + sqlx, running the same endpoints and queries, was 3.3× faster with no database, 1.5–1.9× faster on the programme read, and about the same under moderate mixed load.

## Setup

| | |
|---|---|
| Machine | Intel i7-7700 (4 cores), 31 GB RAM, Docker. Postgres 17.6 and the load generator share the host. |
| App limits | Every contender runs in Docker with **1 CPU and 4 GB**, one at a time (the others stopped) |
| Database | One Postgres with the same dataset for everyone: 10k users, 51 conferences, 100k talks, ~400k reviews. Pool size 20 (PHP: one persistent connection per worker) |
| Contenders | **Podium**: Laravel Rust 0.1.4, release build, stripped, mimalloc. **Laravel PHP 13.45**: Octane 2.26 on FrankenPHP 1.14 / PHP 8.5.13, 4 workers, OPcache, config/route/event cache. **Axum 0.8 + sqlx 0.9**: the same Tokio/sqlx versions as Podium, no Laravel layer. |
| Endpoints | One shared contract ([CONTRACT.md](CONTRACT.md)). The twins return the same JSON shapes, and Axum's even matches Podium's validation messages. |
| Tools | oha 1.17 (closed loop, 64 connections, 30 s) and k6 2.4 (open loop). Every request sends `Accept-Encoding: identity`, so nobody pays for compression. |
| S0 | Laravel's [benchmark repo](https://github.com/laravel/laravel-framework-benchmarking-2026) at `c506879`: their Rust and PHP chirp apps, MySQL 8.4, their k6 script. The ramp was 1→2,000 req/s over 10 min instead of their 20. All deviations are listed in [s0/README.md](s0/README.md). |

## Results

### Peak throughput (higher is better)

| Scenario | Laravel Rust | Laravel PHP | Plain Axum | Rust ÷ PHP | Axum ÷ Rust |
|---|---:|---:|---:|---:|---:|
| **S0**: Laravel's own apps, their ramp, best clean 10 s | **1,701** | **93.3** | – | **18.2×** | – |
| **S1**: `GET /api/ping`, no DB (median of 3) | 19,745 | 942 | 65,298 | 21.0× | 3.3× |
| **S2**: programme page, 100k-talk DB, closed loop (median of 3) | 641 | 265 | 1,190 | 2.4× | 1.9× |
| **Ramp**: programme, Laravel's method (best clean 10 s) | 755 | 278 | 1,137 | 2.7× | 1.5× |

### Latency under moderate load (lower is better)

| Scenario | Laravel Rust p50 / p95 / p99 | Laravel PHP | Plain Axum |
|---|---|---|---|
| **S3**: 100 req/s, 70% reads (`/me`, programme), 20% validated creates, 10% invalid creates; median of 3 runs | 3.2 / 24.4 / 45 ms | 6.8 / 28.0 / 52 ms | 2.7 / 21.7 / 35 ms |
| **S7**: steady 50 req/s on the programme, 5 min | 3.3 / 7.1 / 9.6 ms | 7.1 / 14.4 / 16.8 ms | 3.0 / 10.3 / 13.0 ms |
| At the ramp's best window | 8.8 / 131 / 181 ms | 715 / 1,082 / 1,138 ms | 8.3 / 58 / 122 ms |

No scenario in S1–S3 or S7 had a single failed request or failed check. (The ramps push past saturation on purpose; the best-window method only counts clean windows.)

### Resources at a steady 50 req/s (S7)

| | Laravel Rust | Laravel PHP | Plain Axum | Laravel's published (Rust / PHP) |
|---|---:|---:|---:|---:|
| CPU (average, % of one core) | **6%** | **21%** | 3% | 4.2% / 52.4% |
| Memory (average) | **38 MB** | **168 MB** | 26 MB | 16 MB / 134 MB |
| Image size | 188 MB | 955 MB | 125 MB | |

## Why the gap shrinks once there's a database

- **PHP runs out of CPU first.** In S2 and the ramp, the PHP container ran at 92–99% of its one core. That's interpreting PHP and rebuilding request state on every request, even with Octane keeping the app booted.
- **The Rust apps don't.** Podium used about 41% of its core at peak S2 throughput, and Axum about 37%. Their limit was Postgres: four queries per request, including a `count(*)` for the paginator over roughly 2,000 matching talks.
- **So the framework's share shrinks.** The more of each request the database does, the smaller the framework's part. Laravel's test (200 rows, simple reads) keeps the database cheap, so it mostly measures framework overhead, which is why it lands near our S1 ratio rather than our S2 ratio.

**Open question.** Podium does about half Axum's throughput on S2. Yet it isn't CPU-bound, and it sends the same four queries with the same plans (we logged them). Axum selects named columns where Podium uses `SELECT *`, but that's too small a difference to explain 2×. Our working hypothesis is that Laravel Rust holds a pooled connection for longer per request, which caps throughput at the same pool size of 20. Profiling this is a follow-up.

## Caveats

- **One machine, not Laravel's cloud.** The load generator and Postgres share the 4 cores with the app under test, so absolute numbers carry noise. Podium's S2 runs ranged from 591 to 773 req/s. The ratios, and the matching S0 reproduction, are the robust part. Another idle Docker stack (about 9% CPU) was running throughout.
- **PHP keeps its defaults.** It ran with Octane's defaults (`--max-requests=500`, 4 workers per CPU) and one DB connection per worker, as a stock deployment would. A tuned setup might close some of the gap.
- **The twins aren't byte-identical.** Axum hand-picks columns and has no middleware stack; that difference is what it's there to measure. PHP's validation messages use Laravel PHP's wording.
- **Not run yet:** S4 (cache-hit read) and S6 (WebSockets) need Phase 3 (Reverb, cache) first. S5 (queue throughput) also hasn't been run. S8 (developer cost) has data only: a cold release build took 7 min 53 s, with 755 s of cargo inside Docker, against 137 s for Laravel's S0 PHP image.

## What this means in practice

If you're choosing between Laravel PHP and Laravel Rust for a database-backed API:

- **Expect 2–3× more throughput per core** at saturation, not 18×.
- **Expect about half the latency** at normal load, and **much better tail latency** near capacity: PHP's p50 was 715 ms at its peak, Rust's under 10 ms.
- **Expect about 3.5× less CPU and 4× less memory** at the same traffic, which is where hosting bills shrink.
- **Pay for it in slower builds**, a beta framework, and Rust's learning curve; see [../FINDINGS.md](../FINDINGS.md).

## Reproduce

```bash
make up                                   # Postgres etc.
cd app && laravel migrate && laravel db:seed bench && cd ..
bench/s0/fetch.sh                         # Laravel's repo at the pinned SHA
bench/scripts/campaign.sh                 # about 1.5 h: podium, php, axum, then S0
python3 bench/scripts/summarize.py bench/results/<date> > summary.json
```
