# Podium twin: Laravel PHP (Octane + FrankenPHP)

The benchmark endpoints of Podium (`app/`) rebuilt in Laravel 13 on PHP 8.5, served by
Octane on FrankenPHP with 4 workers, the setup Laravel used in its own benchmark.
It reads and writes Podium's own Postgres tables and has no migrations of its own.

| | Version |
|---|---|
| Base image | `dunglas/frankenphp:1.14.0-php8.5.13-bookworm` (FrankenPHP 1.14.0, Caddy 2.11.9, PHP 8.5.13 ZTS) |
| Composer | `composer:2.11.3` (build stage only) |
| Laravel | `laravel/framework` 13.45.0 (skeleton `laravel/laravel` 13.11.0) |
| Octane | `laravel/octane` 2.26.0 |

The exact package versions are pinned in `composer.lock`.

## Run it

```bash
make up              # from the repo root: Podium's Postgres (and the rest)
make twin-php-up     # = docker compose -f twins/compose.yaml up -d --build laravel-php
curl http://127.0.0.1:58101/api/ping
make twin-php-down
```

The container joins the `lrlab_default` network and talks to `postgres:5432`. All settings
come from the environment in `twins/compose.yaml`; `.env.example` lists them, and no `.env`
is used. `APP_KEY` is generated at start when empty, since the twin encrypts nothing.

## Endpoints

| Method | Path | Notes |
|---|---|---|
| GET | `/api/ping` | `{"ok":true}`, no DB |
| GET | `/api/v1/conferences/{slug}/program?page=N` | public; talks with status `accepted` or `confirmed`, speaker eager-loaded, `id DESC`, 20 per page, `LengthAwarePaginator` JSON; items are `{id,title,summary,level,format,tags,speaker:{id,name,bio}}` |
| GET | `/api/v1/me` | bearer token; `{id,name,email,role,bio}` |
| POST | `/api/v1/conferences/{slug}/talks` | bearer token; `403` when the CFP is closed (checked before validation), `422` on invalid input, `201` with the new draft talk |

Auth is a custom request guard (`Auth::viaRequest('podium-token')` in `AppServiceProvider`),
not Sanctum: Podium stores `sha256_hex(plain)` in `personal_access_tokens.token_hash`.
The lookup is one query (`users` joined to `personal_access_tokens`).

## Production settings

- `APP_ENV=production`, `APP_DEBUG=false`, `LOG_LEVEL=warning` to stderr.
- `route:cache` and `event:cache` at build; `config:cache` at container start (it bakes in the env).
- Composer autoloader `--classmap-authoritative`, no dev dependencies.
- OPcache on with `validate_timestamps=0` (`docker/php.ini`); JIT left at PHP's default (off).
- `OCTANE_WORKERS=4`, Octane's default `--max-requests=500`, Caddy log level `WARN`.
- Limits from compose: `cpus: 1`, `mem_limit: 4g`.
- Database "pool": PHP has no connection pool. Each Octane worker keeps one persistent
  Postgres connection, so the twin uses at most 4 connections.
- Octane's stock Caddyfile compresses responses (`zstd br gzip`) when the client sends
  `Accept-Encoding`. Keep that in mind when comparing body sizes.
