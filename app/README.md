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
| POST | `/talks/{id}/decision` | the conference's organiser: `accepted` or `rejected` |
| POST | `/talks/{id}/votes` | signed in, while `public_voting` is on for the talk's conference: one upvote per programme talk |

When a user may not see a record at all, the API returns `404` rather than `403`, so it doesn't reveal that the record exists.

## Limits, flags and tracing

- **Rate limits.** Drafting a talk and submitting one share a per-speaker budget of `PODIUM_SUBMISSION_LIMIT_PER_MINUTE` (default 5); posting reviews is limited per reviewer by `PODIUM_REVIEW_LIMIT_PER_MINUTE` (default 30). Over the limit the API answers `429` with `Retry-After`. `0` turns a limit off; the benchmark container does that for submissions.
- **Public voting.** The `public_voting` flag is stored per conference in the `features` table. Toggle it with `laravel podium:voting {slug} --on` (or `--off`; no flag prints the state). While it's on, the programme adds `votes` to each talk; while it's off, the programme's shape is unchanged.
- **GitHub avatars.** The `users.fetch_github_avatar` job calls the GitHub API (5 s timeout, 3 attempts on connection errors and 5xx, 15 s total); a speaker's `avatar_url` then shows in `/me` and, when set, in the programme's speaker object. `GITHUB_TOKEN` is optional.
- **Traces.** `make -C .. up-otel` starts Grafana LGTM; set `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT=http://127.0.0.1:54318/v1/traces` and open Grafana at http://127.0.0.1:53000 (Explore → Tempo). Requests, SQL queries and queued jobs each get spans; tests keep `OTEL_SDK_DISABLED=true`.
