# Podium

A conference talk-submission API built on [Laravel Rust](https://laravel.com/rust/docs) 0.1.
Speakers draft and submit talks, reviewers score them, and organisers decide.
The public gets a programme of accepted talks.

## Run it

```bash
make -C .. up            # postgres, valkey, s3, mailpit
cp .env.example .env     # first time only, then: laravel key:generate
laravel migrate:fresh --seed
laravel serve            # http://127.0.0.1:8000
cargo test               # feature tests (isolated DB per test)
```

`laravel db:seed bench` adds the benchmark data set: 10k users, 100k talks and about 400k reviews, in roughly 2 minutes.
Seeded logins use the password `password`, for example `speaker@example.com` and `organizer@example.com`.

## API (`/api/v1`)

Authenticate with `Authorization: Bearer <token>`, using a token from register or login.

| Method | Path | Who |
|---|---|---|
| POST | `/auth/register` | anyone → `201 {user, token}` |
| POST | `/auth/tokens` | anyone, 5 failed attempts per minute → `201 {token}` |
| DELETE | `/auth/tokens/current` | signed in → `204`, revokes the token |
| GET | `/me`, `/me/talks` | signed in |
| PATCH | `/me` | signed in: `name`, `bio`, `github_username` (only the fields sent); a new GitHub username queues an avatar lookup |
| GET | `/conferences`, `/conferences/{slug}` | anyone |
| POST / PATCH | `/conferences`, `/conferences/{slug}` | organisers (PATCH: the conference's own organiser only) |
| GET | `/conferences/{slug}/program` | anyone: accepted talks, paginated |
| GET | `/conferences/{slug}/talks?status=&level=&format=&q=` | the organiser and reviewers |
| GET | `/conferences/{slug}/dashboard` | the conference's organiser: counts by status, reviews, average score, top tags, submissions in the last 24 h |
| POST | `/conferences/{slug}/talks` | signed in, while the CFP is open |
| GET / PATCH / DELETE | `/talks/{id}` | the speaker (PATCH changes only the fields sent; DELETE works on drafts only) |
| POST / DELETE | `/talks/{id}/submission` | the speaker: submit a draft, or withdraw a submitted talk |
| GET / POST | `/talks/{id}/reviews` | reviewers (one review per talk); the organiser can read |
| POST | `/talks/{id}/decision` | the conference's organiser: `accepted` or `rejected`; `409` while another decision on the same talk holds the lock |
| POST | `/talks/{id}/slides` | the speaker: multipart field `slides`, a PDF of at most 10 MB → `201` with `status: pending` |
| GET | `/talks/{id}/slides` | the speaker, the organiser and reviewers: sha256, size, status and, once published, a 15-minute download URL |
| GET | `/conferences/{slug}/leaderboard` | the organiser and reviewers: top 20 submitted talks by average score, cached for 60 s |
| POST | `/broadcasting/auth` | signed in: authorises a Pusher/Echo subscription to `private-conference.{id}` (organiser and reviewers) |
| POST | `/talks/{id}/votes` | signed in, while `public_voting` is on for the talk's conference: one upvote per programme talk |

When a user may not see a record at all, the API returns `404` rather than `403`, so it doesn't reveal that the record exists.

## Realtime, storage and cache

Run `laravel reverb:start` (WebSockets on `ws://127.0.0.1:58080`) and `laravel queue:work` alongside `laravel serve`.

- **Live scores.** After `RecalculateTalkScore` refreshes a talk's aggregates it broadcasts `ScoreUpdated { talk_id, review_count, average_score }` on `private-conference.{id}`. Point Echo or `pusher-js` at `authEndpoint: '/api/v1/broadcasting/auth'` with the bearer token in the headers. The framework's own `/broadcasting/auth` sits in the web group (session + CSRF) and refuses tokens with `419`.
- **Slides.** Uploads are hashed on a blocking thread, stored content-addressed on the `s3` disk (SeaweedFS at `127.0.0.1:58333`, bucket `podium`) at `talks/{id}/slides/{sha256}.pdf`, then a job chain runs: `ScanSlides` (PDF magic bytes and an `%%EOF` trailer → `clean` or `rejected`) → `PublishSlides` (`clean` → `published`). Download URLs are S3 presigned URLs minted per request, since a stored one would expire. Jobs for an upload that has since been replaced do nothing.
- **Leaderboard.** Raw SQL ordered by average score, then review count desc, then id, cached in the default store (`CACHE_STORE=redis`, Valkey DB 1) under `conferences.{id}.leaderboard`. `RecalculateTalkScore` and decisions forget the entry.
- **Decision lock.** `cache::lock("talks.{id}.decision", 10s)` around the decision. A second organiser gets `409` straight away rather than waiting, and the status is re-checked under the lock.

## Limits, flags and tracing

- **Rate limits.** Drafting a talk and submitting one share a per-speaker budget of `PODIUM_SUBMISSION_LIMIT_PER_MINUTE` (default 5); posting reviews is limited per reviewer by `PODIUM_REVIEW_LIMIT_PER_MINUTE` (default 30). Over the limit the API answers `429` with `Retry-After`. `0` turns a limit off; the benchmark container does that for submissions.
- **Public voting.** The `public_voting` flag is stored per conference in the `features` table. Toggle it with `laravel podium:voting {slug} --on` (or `--off`; no flag prints the state). While it's on, the programme adds `votes` to each talk; while it's off, the programme's shape is unchanged.
- **GitHub avatars.** The `users.fetch_github_avatar` job calls the GitHub API (5 s timeout, 3 attempts on connection errors and 5xx, 15 s total); a speaker's `avatar_url` then shows in `/me` and, when set, in the programme's speaker object. `GITHUB_TOKEN` is optional.
- **Traces.** `make -C .. up-otel` starts Grafana LGTM; set `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT=http://127.0.0.1:54318/v1/traces` and open Grafana at http://127.0.0.1:53000 (Explore → Tempo). Requests, SQL queries and queued jobs each get spans; tests keep `OTEL_SDK_DISABLED=true`.
