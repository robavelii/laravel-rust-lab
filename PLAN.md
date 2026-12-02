# Laravel Rust Lab: showcase API and benchmark plan

Goal: build one working API that uses every major Laravel Rust feature, then measure
it fairly against Laravel PHP and plain Axum. The aim is to find out whether the
"18× faster" claim holds up off Laravel's own test bench.

Status: Phases 0–1 done; Phase 2 (async) in review; Phase 5a (Laravel PHP twin) merged; Phase 5b (Axum twin) and the Phase 6 benchmark rig are in progress. Date: 2026-12-02. Laravel Rust 0.1 beta was
released 2026-12-01.

---

## 1. What we know going in

| Item | Fact | Source |
|---|---|---|
| Version | 0.1 beta (pre-1.0, APIs may break) | install docs |
| Crate / CLI | `laravel-rust` crate; `laravel` CLI (`laravel new app --rust`, `laravel dev`, `laravel migrate`) | install docs |
| Built on | Axum + Tokio | launch coverage |
| Requires | Rust ≥ 1.99, Node LTS, Git | install docs |
| DBs | Postgres (default), MySQL, SQLite (selected with a cargo feature) | install docs |
| Queue drivers | database (default), redis, sqs, cloud, sync, discard | queues docs |
| The 18× claim | Laravel Rust 1,774 RPS vs Laravel PHP 97 RPS | Laravel benchmark post |
| How it was measured | k6 ramping 1→2,000 RPS over 20 min. Best 10 s window with zero failures. 1 vCPU / 4 GiB per app on Laravel Cloud. MySQL 8.4. Only **200 rows**, **read-only**, 2 endpoints. PHP side was Octane + FrankenPHP with 4 workers. | benchmark repo README |
| Their own caveat | At a steady 50 RPS, p50 was 62 ms vs 78 ms: almost the same. The difference is CPU (4% vs 52%) and RAM (16 MB vs 134 MB). | benchmark post |

What their benchmark **didn't** test: writes, auth, validation, queues, realistic
data sizes, cache, WebSockets, and the cost of Laravel's layer over plain Axum.
Those are the gaps this lab fills.

**This machine:**
- CPU: i7-7700, 4 cores.
- RAM: 31 GB, but about 27 GB is in use by the running ETBC and Milo Docker stacks.
- Already installed: Rust 1.100.1 (via `~/.cargo/bin`, which is not on PATH in non-login shells), Node 24, Docker.
- Missing: the `laravel` CLI, PHP, k6 and oha.
- An `otel-lgtm` container (Grafana + Tempo) is already running and can collect the OpenTelemetry traces.

---

## 2. The showcase app: "Podium", a conference talk-submission API

The domain is chosen because it naturally needs every subsystem. Speakers submit
talks. Reviewers score them. Organisers accept talks. An acceptance workflow then
runs for several days.

### Feature coverage map

| Laravel Rust feature | Where Podium uses it |
|---|---|
| Routing, route model binding, `/up` health | `api.rs`: `/api/v1/talks/{talk}`, `/events/{event}/talks` |
| Middleware | Request-ID, JSON-only, auth guard, per-route rate limits |
| Validation (`#[laravel::input]`, `#[validate]`, `Sometimes<T>`) | `NewTalk`, `UpdateTalk`, `NewReview` inputs. Errors return 422 JSON. |
| Authentication + hashing + password reset + email verification | Register, login, token auth, password reset, email verification |
| Authorization (`anyone` / `authenticated` / custom `authorize`) | Only the speaker edits their own talk. Only reviewers score. Only organisers decide. |
| Social login | GitHub login (optional; needs an OAuth app) |
| ORM: `#[model]`, `belongs_to` / `has_many`, enums, JSON columns, eager loading | Event → Talk → Review → User. `TalkStatus` enum. `tags` stored as a JSON column. |
| Query builder, pagination, search, raw SQL (`db::query!`) | Filtered and paginated talk list. Leaderboard computed with raw SQL. |
| Migrations, seeders, factories | Schema plus a seeder sized for benchmarks (10k users, 100k talks, ~400k reviews) |
| Serialization safety | Check that `password_hash` cannot leak in any JSON response (this is enforced at compile time) |
| Queues: jobs, retries/backoff, chains, batches, `failed` hook | Slide upload runs a chain: scan → thumbnail → index. A batch sends decision emails. |
| Durable workflows | Acceptance flow: email the speaker, wait up to 7 days for a confirm webhook, send a reminder on day 5, auto-decline on timeout |
| Events + queued listeners | `TalkSubmitted`, `ReviewAdded`, `TalkDecided` |
| Broadcasting + Reverb (WebSockets) | Live score updates on the `event.{id}` channel |
| Mail (Mailable, HTML + text, `log` mailer → Mailpit) | Confirmation, reminder and decision emails |
| Notifications (mail + Slack) | Notify the organiser channel when a review is added (Slack is optional) |
| Cache + atomic locks | Leaderboard cache. A lock stops two organisers deciding the same talk at once. |
| Rate limiting | Submit at most 5 per minute. Login limited by attempt count. |
| File storage (local, then S3) | Upload slide PDFs to SeaweedFS, which speaks the S3 API (MinIO's public images are gone) |
| HTTP client | Fetch the speaker's GitHub avatar |
| Task scheduling | Nightly digest. Every hour, sweep stale drafts. |
| Feature flags | `public_voting`: when on, opens a public upvote endpoint |
| Console commands | `laravel podium:close-cfp {event}` |
| Concurrency (`task::try_join!`, `spawn_blocking`) | Event dashboard runs its queries in parallel. PDF hashing runs on a blocking thread. |
| OpenTelemetry | Send traces to the existing `otel-lgtm` container; inspect request, SQL and job spans |
| Testing (`#[laravel::test]`, fakes, DB refresh, parallel) | Feature tests per endpoint. Queue, mail and event fakes. Workflow tested with a controllable clock. |

I'll write down every place the beta lacks or breaks a feature in
`FINDINGS.md`. That file is half the value of the exercise.

---

## 3. Benchmark design

### Contenders

The same benchmark endpoints are built in each stack. Full feature parity is not
needed for the comparison stacks.

1. **Laravel Rust:** Podium itself.
2. **Laravel PHP 13:** an Octane + FrankenPHP twin, as in Laravel's test. A PHP-FPM + nginx variant is optional, because that is how most people actually run Laravel.
3. **Plain Axum + sqlx:** shows how much the Laravel layer costs on top of the same engine.

### Fairness rules

- Every app runs in Docker limited to **1 CPU and 4 GB** (`--cpus=1 --memory=4g`). This matches Laravel's Cloud instance and leaves cores free for the database and load generator.
- Postgres gets its own container (1 CPU). The load generator gets the remaining cores.
- **Stop the ETBC and Milo stacks during the runs.** They use about 27 GB of RAM and CPU, which would turn the results into noise.
- Use release builds only: `APP_DEBUG=false`, PHP config/route cache plus OPcache, and the same DB pool size everywhere.
- Each scenario gets a warm-up, then **3 runs**. Report the median, plus p50/p95/p99 latency, error rate, CPU and RSS (from `docker stats`).
- Record all versions and the exact commands in `bench/RESULTS.md`.

### Scenarios

| # | Scenario | What it answers |
|---|---|---|
| S0 | **Reproduce Laravel's test.** Clone `laravel/laravel-framework-benchmarking-2026` and run their own Rust and PHP chirp apps locally: MySQL, 200 rows, their k6 ramp, scaled down to 1→2,000 RPS over 10 min. | Does the 18× hold up on our hardware? |
| S1 | Framework floor: `GET /api/ping` returning JSON, with no DB | Raw framework overhead |
| S2 | Realistic read: paginated, filtered talks from 100k rows with eager-loaded relations | Does the gap shrink once the DB is the bottleneck? |
| S3 | Authenticated mix: 70% reads, 20% validated writes, 10% review + event dispatch | Real-API behaviour, which they didn't test |
| S4 | Cache-hit read: the leaderboard (Redis/Valkey) | Cost when the work is mostly network I/O |
| S5 | Queue throughput: 50k jobs, database driver vs redis driver, 1 and 4 workers | Jobs per second, and how drain time scales |
| S6 | WebSockets: Reverb with 5k connections and broadcast fan-out | Connections held, and broadcast p95 |
| S7 | Steady 50 RPS for 5 minutes | CPU and RAM headroom (their strongest real claim) |
| S8 | Developer cost: cold build, incremental build, binary/image size, cold-start time, test-suite time | What the speed costs you day to day |

**Tools:**
- **k6** with the `ramping-arrival-rate` executor, for open-loop load, the S0 replica and WebSockets.
- **oha** for quick closed-loop maximum-throughput checks.
- `docker stats` sampled every second for resource use.

### Output

- Raw k6 JSON summaries go in `bench/results/`.
- `bench/REPORT.md` plus a chart page compare RPS, latency percentiles and resources for each scenario.
- The report ends with a plain verdict: where Laravel Rust is clearly better, where it makes no difference, and what it costs.

---

## 4. Phases

| Phase | Work | Size |
|---|---|---|
| 0. Setup | Install the `laravel` CLI, k6 and oha. Docker Compose for Postgres, MySQL, Valkey, SeaweedFS (S3) and Mailpit. Add the cargo bin directory to PATH. | ½ day |
| 1. Core API | Scaffold the project and strip the frontend down. Models, migrations, auth, validation, authorization, pagination, seeders. | 1–1½ days |
| 2. Async | Jobs, chains, batches, events and listeners, mail, notifications, scheduler, acceptance workflow | 1–1½ days |
| 3. Edges | Reverb, storage via SeaweedFS S3, cache and locks, rate limits, feature flags, HTTP client, console command, OTel | 1 day |
| 4. Tests | Feature tests and fakes; a CI workflow (cargo test, clippy, fmt) | ½–1 day |
| 5. Twins | The bench endpoints rebuilt in Laravel PHP (Octane) and in plain Axum + sqlx | 1 day |
| 6. Bench | Scenarios S0–S8, 3 runs each | 1 day (mostly waiting) |
| 7. Report | `REPORT.md`, charts, `FINDINGS.md` (beta bugs and gaps) | ½ day |

Total: about 6–8 working days. Each phase is one PR, reviewed and merged before
the next starts.

---

## 5. Risks

- **The beta is one day old.** Some docs pages (workflows, policies, the full cache driver list) weren't fully read yet. I'll verify each API against `laravel.com/rust/docs/0.x` while building, and log anything that's broken or missing rather than work around it silently.
- **This is not Laravel's hardware.** We use one 4-core desktop, not Cloud instances, so absolute numbers will differ. The ratios and the S0 replica are what to compare.
- **Load generator on the same box.** Pinning the apps to cgroup CPU limits reduces the interference, but doesn't remove it. Results will say so.
- **Rust 1.100 vs "≥ 1.99"** should be fine. If the crate pins a toolchain, I'll follow it.
- **Reproducing their exact Cloud setup** needs a paid Laravel Cloud Growth plan. That is out of scope unless you want it.

---

## 6. Decisions (settled 2026-12-02)

1. **ETBC and Milo Docker stacks:** stopped, with auto-restart turned off. You start them manually when you need them.
2. **Repo:** private `robavelii/laravel-rust-lab`. One PR per phase, merged when CI is green.
3. **Optional extras** (a PHP-FPM variant, GitHub social login, Slack notifications): skipped unless you ask for them.
