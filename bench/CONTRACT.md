# Benchmark endpoint contract

Every contender (Podium on Laravel Rust, the Laravel PHP Octane twin, the plain Axum twin)
exposes these four endpoints with the same behaviour, so the k6 scripts in `k6/` run unchanged
against each one. Only these endpoints need parity; the rest of Podium's API does not.

## Base URLs

| Contender | Base URL | Notes |
|---|---|---|
| Podium (Laravel Rust) | `http://127.0.0.1:58100` | bench container (`bench/compose.yaml`) |
| Podium (dev server) | `http://127.0.0.1:8000` | `laravel serve`; for script development only, never for results |
| Laravel PHP (Octane + FrankenPHP) | `http://127.0.0.1:58101` | `twins/` |
| Plain Axum + sqlx | `http://127.0.0.1:58102` | `twins/` |

All three use the same Postgres schema and data (Podium's migrations and `bench` seeder).

## Endpoints

### S1 framework floor: `GET /api/ping`

No database, no auth.

```
200 application/json
{"ok":true}
```

### S2 realistic read: `GET /api/v1/conferences/{slug}/program?page=N`

Public. The conference's talks with status `accepted` **or** `confirmed`, newest first
(`id` descending), **20 per page**, with each talk's speaker eager-loaded (no N+1).
Unknown slug → `404`. Body is a length-aware paginator in Laravel's shape, with each talk
trimmed to the public fields:

```
200 application/json
{
  "current_page": 1,
  "data": [
    { "id": 123, "title": "...", "summary": "...", "level": "beginner", "format": "talk",
      "tags": ["rust"], "speaker": { "id": 7, "name": "...", "bio": null } }
  ],
  "per_page": 20,
  "total": 800,
  "last_page": 40,
  ...
}
```

The k6 scripts rely on `data`, `current_page` and `last_page` (or `total` and `per_page`), and
check `data.length <= 20`, an integer `id` and string `title` on every talk, and a `speaker`
object with an integer `id`. Speaker JSON never includes the email or password hash.

### S3 authenticated read: `GET /api/v1/me`

`Authorization: Bearer <token>`. Returns the signed-in user. Missing or unknown token → `401`.

```
200 application/json
{"id": 7, "name": "...", "email": "...", "role": "speaker", ...}
```

Tokens are rows in `personal_access_tokens` whose `token_hash` is the lowercase hex SHA-256 of
the plain token: `encode(sha256(convert_to(token, 'UTF8')), 'hex')`. `scripts/make-token.sh`
inserts one for a seeded user, so every contender authenticates the same token the same way.
The lookup loads the token's user (one query with the user, or a join).

### S3 validated write: `POST /api/v1/conferences/{slug}/talks`

`Authorization: Bearer <token>`, `Content-Type: application/json`, `Accept: application/json`.

```json
{
  "title": "string, required, ≤ 255 chars",
  "summary": "string, required, ≤ 5000 chars",
  "level": "beginner | intermediate | advanced",
  "format": "talk | workshop | lightning",
  "tags": ["optional, ≤ 5 items, distinct, each a non-empty string ≤ 30 chars"]
}
```

- Valid → `201` with the created talk (status `draft`, owned by the token's user).
- Invalid → `422` with `{"message": "...", "errors": {"field": ["..."]}}`.
- No token → `401`. Unknown slug → `404`. CFP closed → `403`.

The bench conference must have its CFP open (`cfp_closes_at` in the future).

## Fairness notes

- Any per-user submit rate limit (Podium plans "5 per minute") must be off or raised
  out of the way for S3 on **every** contender, or none, and the choice recorded in `RESULTS.md`.
- Same DB pool size everywhere (`DB_MAX_CONNECTIONS=20` by default, Laravel's own choice).
- Release builds, `APP_DEBUG=false`, PHP config and route caches plus OPcache.
- No response compression for S1 to S8. Every k6 request sends `Accept-Encoding: identity`
  and checks that no `Content-Encoding` comes back, so a contender that compresses on request
  (the Laravel PHP twin does) doesn't pay compression CPU. (S0 is different: Laravel's
  benchmark measures through Laravel Cloud's gzip edge; see `s0/README.md`.)
