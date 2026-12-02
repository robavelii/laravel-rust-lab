# Laravel Rust Lab

A hands-on test of [Laravel Rust](https://laravel.com/rust/docs), the 0.1 beta released 2026-12-01:

1. **Podium:** a conference talk-submission API that uses every major framework feature.
2. **A fair benchmark** comparing it with Laravel PHP (Octane) and plain Axum + sqlx, including a local rerun of Laravel's own "18×" test.

**Results:** [bench/REPORT.md](bench/REPORT.md). Laravel's 18× reproduces on their own tiny app (we measured 18.2×). On a realistic database-backed API, Laravel Rust is **6.4× Laravel PHP** when the query is properly indexed, and **2.4–2.7×** when the database is the bottleneck. It also uses about 4× less memory.

See [PLAN.md](PLAN.md) for the full plan and phases, and [FINDINGS.md](FINDINGS.md) for what we learned about the beta along the way.

## Prerequisites

- Rust ≥ 1.99 (`rustup`), Node LTS, Docker, Git
- Laravel CLI: `curl -fsSL https://laravel.com/install.sh | sh`, then check with `laravel --version`
- oha (`cargo install oha --locked`); k6 runs from the Docker image, so no install is needed

## Local services

```bash
make up        # postgres, valkey, s3 (SeaweedFS), mailpit
make up-bench  # adds mysql 8.4 for the benchmark replica
make down      # stop and keep data   |   make nuke   # stop and delete volumes
```

| Service | Address | Credentials |
|---|---|---|
| Postgres 17 | `127.0.0.1:55432` | `podium` / `podium`, db `podium` |
| MySQL 8.4 (bench profile) | `127.0.0.1:53306` | `chirps` / `chirps`, db `chirps` |
| Valkey 8.1 | `127.0.0.1:56379` | none |
| S3 (SeaweedFS 3.97) | `http://127.0.0.1:58333` | `podium-local` / `podium-local-secret`, bucket `podium` |
| Mailpit | SMTP `127.0.0.1:51025`, UI http://127.0.0.1:58025 | none |

All of these are local development values bound to 127.0.0.1. None are real secrets.

## Layout

```
PLAN.md        plan, feature map, benchmark design
infra/         docker compose for backing services
app/           Podium, the Laravel Rust app; see app/README.md
twins/         Laravel PHP and plain Axum versions of the bench endpoints (Phase 5)
bench/         k6 scripts, raw results, report (Phase 6+)
```
