# Axum twin

Podium's benchmark endpoints in plain Axum 0.8 + sqlx 0.9, with no Laravel layer, so the
benchmark can show what Laravel Rust costs on top of the same engine. It reads and writes
Podium's own Postgres schema and never migrates it.

| Method | Path | Notes |
|---|---|---|
| GET | `/api/ping` | `{"ok":true}`, no DB |
| GET | `/api/v1/conferences/{slug}/program?page=N` | accepted/confirmed talks, 20 a page, Laravel paginator shape, speakers eager-loaded in one query |
| GET | `/api/v1/me` | bearer token → `{id,name,email,role,bio}` |
| POST | `/api/v1/conferences/{slug}/talks` | bearer token; 404, then 403 when the CFP is closed, then 422 validation, then 201 |

Configuration comes from the environment: `DATABASE_URL` (required), `DB_POOL_SIZE` (default 10)
and `BIND_ADDR` (default `0.0.0.0:8080`).

## Run

```bash
make -C ../.. up   # Podium's Postgres, seeded with `laravel migrate:fresh --seed` in app/

# locally
DATABASE_URL=postgres://podium:podium@127.0.0.1:55432/podium BIND_ADDR=127.0.0.1:58102 \
  cargo run --release

# in Docker, limited to 1 CPU and 4 GB like the other contenders
docker compose -f ../compose.yaml up -d --build axum

curl -s http://127.0.0.1:58102/api/ping
curl -s 'http://127.0.0.1:58102/api/v1/conferences/rustconf-addis/program?page=1'
```

Checks: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
