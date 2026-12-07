# Is Laravel Rust really 18× faster? Benchmark report

Run on 2026-12-02, with a full indexed rerun on 2026-12-03 · laravel-rust 0.1.4 · one 4-core desktop · raw data in
[`report/2026-12-02-summary.json`](report/2026-12-02-summary.json) and [`report/2026-12-03-summary.json`](report/2026-12-03-summary.json)

## Verdict

**The 18× is real, but it describes Laravel's tiny test app, not a typical API.**

- **We reproduced it.** We ran Laravel's own benchmark apps, with their own k6 script, on our hardware. Their Rust app reached **1,701 req/s** and their PHP app **93.3 req/s**: **18.2×**. Laravel published 1,774 vs 97, which is 18.3×.
- **On a realistic API it's 2.4× to 6.4×, depending on your queries.** Podium's public programme endpoint runs a paginated query over a 100k-talk dataset with eager-loaded speakers.
  - **Unindexed query: 2.4–2.7×.** In our first runs the query was missing an index, so the Rust apps waited on Postgres.
  - **Indexed query: 5.7–6.4×.** With the index added, Laravel Rust does **1,655–1,820 req/s** against PHP's **286–291**. A full rerun of every scenario with the index confirmed it (Round 3).
  - **Why it moves so much:** PHP is limited by its own CPU either way, so the index barely helps it. Rust is limited by whatever is slowest, so a slow database hides most of its advantage.
- **Without a database it's 21×.** On a bare JSON endpoint Laravel Rust does about 19,700 req/s against PHP's 942. That's the framework overhead on its own.
- **The lasting wins are resources and latency.** At a steady 50 req/s, Laravel Rust used **6% of a core and 38 MB**, against PHP's **21% and 168 MB**. At 100 req/s of mixed authenticated traffic its p50 was 3.2 ms against PHP's 6.8 ms.
- **Round 2 (Podium only):**
  - A cached read serves about **3,660 req/s**, 5× the uncached programme read.
  - The Redis queue drains **5,300–6,800 jobs/s**, against about 1,900 for the database driver.
  - Reverb delivered **every message to 5,000 WebSocket clients** at a p50 of 33 ms, using about 3% of a core.
- **The Laravel layer costs something over plain Axum.** Axum + sqlx, running the same endpoints and queries, was 3.3× faster with no database, **1.8× faster on the indexed programme read**, and about the same under moderate mixed load. Once both are CPU-bound, a request costs Podium about 0.52 ms of CPU against Axum's 0.27 ms.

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
| **S2**: programme page, 100k-talk DB, **with the `(conference_id, id)` index**, closed loop (median of 3) | **1,820** | **286** | **3,259** | **6.4×** | 1.8× |
| S2 *without* that index (first round) | 641 | 265 | 1,190 | 2.4× | 1.9× |
| Ramp: programme, Laravel's method, best clean 10 s, *without the index* | 755 | 278 | 1,137 | 2.7× | 1.5× |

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

## Why the ratio depends on your database

- **PHP runs out of CPU first.** In every S2 run the PHP container used 92–99% of its one core. That's interpreting PHP and rebuilding request state on every request, even with Octane keeping the app booted. Making the database faster barely helps it: 265 → 286 req/s with the index.
- **The Rust apps run out of database first, unless the queries are cheap.** In the first round, Podium used only about 41% of its core and Axum about 37%. Both waited on one query.

**The investigation** (what used to be this report's open question):

1. **It isn't the pool or the CPU limit.** Podium's throughput barely moves with pool size: 811, 796 and 872 req/s at pools of 10, 20 and 64. A second CPU doesn't help (851 → 877), and its cgroup was never throttled.
2. **It's one query.** Logging every statement's server-side time showed one query dominating both apps: the paginated talk select, at 5.96 ms per call for Podium against 3.0 ms for Axum. Everything else takes a fraction of a millisecond.
3. **The plan was bad for both.** Postgres walked the talks table's primary key backwards and discarded about 7,000 rows (3,198 buffers) per page. The existing `(conference_id, status, id)` index can't serve `status IN (…) ORDER BY id`.
4. **Podium's version costs more on the server.** Laravel Rust binds the status values as parameters, which gets a generic plan after five executions: about 16% slower in pgbench. It also selects `talks.*`, and each request makes one extra query (the feature-flag read). Under load, all of that adds up.
5. **The fix is an index on `(conference_id, id)`.** That's migration `2026_12_03_300000`. The query drops from about 4.2 ms to 0.5 ms (141 buffers), and Podium goes from about 850 to **1,820–1,965 req/s**. Now Podium is CPU-bound: 96% of its core, throttled. The remaining 1.8× gap to Axum is the Laravel layer's per-request CPU: middleware, route model binding, hydrating whole rows, the flag read and paginator serialization.

A partial index on `status IN ('accepted','confirmed')` would **not** have helped Podium: Postgres can't prove a partial-index predicate against bound parameters.

**Laravel's own test**, with 200 rows and simple reads, keeps the database cheap. So it mostly measures framework overhead, which is why it lands near our no-DB (S1) and indexed (S2) ratios.

## Caveats

- **One machine, not Laravel's cloud.** The load generator and Postgres share the 4 cores with the app under test, so absolute numbers carry noise. Podium's S2 runs ranged from 591 to 773 req/s. The ratios, and the matching S0 reproduction, are the robust part. Another idle Docker stack (about 9% CPU) was running throughout.
- **PHP keeps its defaults.** It ran with Octane's defaults (`--max-requests=500`, 4 workers per CPU) and one DB connection per worker, as a stock deployment would. A tuned setup might close some of the gap.
- **The twins aren't byte-identical.** Axum hand-picks columns and has no middleware stack; that difference is what it's there to measure. PHP's validation messages use Laravel PHP's wording.
- **S8 (developer cost) has data only.** A cold release build took 7 min 53 s, with 755 s of cargo inside Docker, against 137 s for Laravel's S0 PHP image. On the second machine below, the same image built in 244 s.
- **S4–S6 cover Podium alone.** The twins don't implement caching, queues or WebSockets, so these scenarios have no Rust-against-PHP ratio. See the next section.

## Round 2: Phase 3 scenarios (Podium only)

These ran after Phase 3 (Reverb, cache, rate limits, feature flags) landed. S2 and S4 ran on the same machine as everything above. S5 and S6 ran on a second machine, a KVM VM with 4 vCPUs (AMD EPYC), 7 GB of RAM and the same Docker limits, because this desktop's Postgres turned out to be very slow at committing (see S5). Raw logs are in `report/2026-12-02-phase3-*`.

### S2 rerun: does the feature-flag read cost anything?

The programme now reads the `public_voting` flag on every request ([FINDINGS #28](../FINDINGS.md)).

| | Before Phase 3 | After Phase 3 |
|---|---:|---:|
| Closed loop, median of 3 (range) | 641 req/s (591–773) | 837 req/s (705–883) |
| Ramp, best clean 10 s | 755 req/s, p50 8.8 ms | 684 req/s, p50 10.3 ms |

**There's no measurable cost.** The two runs point in opposite directions and their ranges overlap, so the extra read is lost in this machine's run-to-run noise. Put another way, the noise on a shared 4-core desktop is about ±15%, so treat any single number above with that in mind.

### S4: cache-hit read (the leaderboard, auth required)

| Cache store | Median of 3 | p50 | p99 |
|---|---:|---:|---:|
| Valkey (`CACHE_STORE=redis`) | **3,658 req/s** | 16 ms | 43 ms |
| Database (`CACHE_STORE=database`) | 2,558 req/s | 22 ms | 59 ms |
| No cache (first request, cold) | 239 ms per request | | |

A cached leaderboard serves about **5× the requests of the uncached programme read**. Valkey beats the database cache store by about 1.4×. Each request still does one database lookup for its bearer token, which is why it doesn't reach S1's numbers.

### S5: queue throughput (50,000 no-op jobs)

| Driver | Workers | Enqueue | Drain | Worker CPU |
|---|---:|---:|---:|---:|
| Database (Postgres) | 1 | 170,000 jobs/s | **1,894 jobs/s** | 41% |
| Database (Postgres) | 4 | 169,000 jobs/s | 1,971 jobs/s | 48% |
| Redis (Valkey) | 1 | 269,000 jobs/s | **5,271 jobs/s** | 54% |
| Redis (Valkey) | 4 | 338,000 jobs/s | 6,789 jobs/s | 68% |

- **Redis is 2.8–3.4× faster** at draining.
- **More workers barely help the database driver.** It's bound by Postgres round trips (claim, mark, delete per job), not by CPU.
- **Commit latency dominates.** The same database run on the original desktop drained only **163 jobs/s**: its Postgres commits are slow, and each job commits. That's why S5 and S6 moved machines. If you run the database driver, its throughput follows your database's commit latency.

### S6: WebSocket fan-out (Reverb, one message per second for 60 s)

| Clients | Subscribed | Delivered | p50 | p95 | Max | Reverb CPU (avg / max) | Reverb memory |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 1,000 | 60,000 / 60,000 | 8 ms | 17 ms | 36 ms | 1% / 2% | 40 MB |
| 5,000 | 5,000 | 300,000 / 300,000 | **33 ms** | 67 ms | 157 ms | 3% / 9% | 100 MB |

Every message reached every client. Latency is measured from the app publishing the message (`bench:broadcast` → Reverb's HTTP API) to each client receiving it. It grows with the number of recipients, because Reverb writes to each socket in turn, but it stays well under a frame at 5,000 clients. Note that `reverb:start` is documented as a **local development server** (single process, in memory), and Laravel points production users to managed Reverb on Laravel Cloud. These numbers describe that development server, and even it barely used any CPU.

## Round 3: full rerun with the index (2026-12-03)

Round 1 ran S3, S7 and the ramps before the `(conference_id, id)` index existed. This round reran S1–S3, S7 and the ramps for all three contenders at `f1dc0be` (index and Phase 3 included), on the same desktop with the same limits. Every S1 and S2 response was checked: all were HTTP 200. Raw data: [`report/2026-12-03-summary.json`](report/2026-12-03-summary.json) and [`report/2026-12-03-campaign.log`](report/2026-12-03-campaign.log).

### Throughput (median of 3, closed loop)

| Scenario | Laravel Rust | Laravel PHP | Plain Axum | Rust ÷ PHP | Axum ÷ Rust |
|---|---:|---:|---:|---:|---:|
| S1: `GET /api/ping`, no DB | 17,649 | 971 | 43,450 | 18.2× | 2.5× |
| S2: programme, indexed | **1,655** (1,623–1,906) | **291** (288–293) | **2,942** (2,566–3,166) | **5.7×** | 1.8× |

- **S2 holds up.** The dedicated S2 rerun gave 6.4×; the full campaign gives 5.7×. Both sit inside this machine's ±15% noise, so read it as "about 6×".
- **Both Laravel apps are CPU-bound now.** Podium used 91–98% of its core in S2 and PHP 100%. Axum used 73–84%, so it still has a little headroom left at this load.
- S1 came out a little lower than in Round 1 for Podium and Axum. S1 has no database, so that's host noise, not the index.

### Latency and resources under moderate load

| Scenario | Laravel Rust | Laravel PHP | Plain Axum |
|---|---|---|---|
| S3: 100 req/s mixed, p50 / p95 / p99 (median of 3) | 3.0 / 22.9 / 35 ms | 7.4 / 33.1 / 93 ms | 2.6 / 23.8 / 41 ms |
| S7: 50 req/s programme, 5 min, p50 / p95 / p99 | 3.6 / **4.4** / 6.0 ms | 7.7 / 14.0 / 20.8 ms | 3.3 / 5.7 / 8.6 ms |
| S7 CPU (average, % of one core) | **6%** | **23%** | 3% |
| S7 memory (average) | 74 MB | 196 MB | 24 MB |

- **The index mostly helps the tail.** Podium's S7 p95 fell from 7.1 to 4.4 ms and its S3 p99 from 45 to 35 ms. Medians barely move, because at 50–100 req/s none of the apps is near its limit.
- **PHP's S3 tail got worse**, p99 52 → 93 ms. That's within this machine's noise, but it's the one number that moved against PHP.
- **Memory is higher for both Laravel apps than in Round 1** (Podium 38 → 74 MB, PHP 168 → 196 MB). Round 1 ran before Phase 3, which added Reverb, OpenTelemetry, rate limiting and feature flags. Axum didn't change and stayed at about 25 MB. CPU didn't change.

### The ramps didn't improve, and we don't know why yet

| Ramp, best clean 10 s | Laravel Rust | Laravel PHP | Plain Axum |
|---|---:|---:|---:|
| Round 1, no index | 755 req/s, p50 8.8 ms | 278 req/s, p50 715 ms | 1,137 req/s, p50 8.3 ms |
| Round 3, indexed | 610 req/s, p50 1,149 ms | 267 req/s, p50 785 ms | 791 req/s, p50 53 ms |

**We don't trust the Round 3 ramps for the Rust apps.** With a query about 8× cheaper they got slower, not faster, while their containers averaged only 38% (Podium) and 22% (Axum) of a core. When an app is that idle and still slow, the bottleneck is outside it: the shared host, the k6 load generator itself (up to 1,500 virtual users on the same 4 cores) or Postgres under thousands of queued connections. The closed-loop S2 runs, which use 64 connections, don't show the problem. PHP's ramp is unchanged, which fits: it's CPU-bound either way.

We haven't rerun the ramps yet, because another large Docker stack now shares this desktop and would add more noise. Until then, **use S2 for peak throughput**, and treat the ramp rows in Results as Round 1 data from before the index.

## What this means in practice

If you're choosing between Laravel PHP and Laravel Rust for a database-backed API:

- **Expect about 6× more throughput per core** when your queries are well indexed, and only **2–3×** when the database is the bottleneck. Not 18× on a real API, and cheap queries matter more than the framework does.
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
