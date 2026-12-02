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
| GET | `/conferences`, `/conferences/{slug}` | anyone |
| POST / PATCH | `/conferences`, `/conferences/{slug}` | organisers (PATCH: the conference's own organiser only) |
| GET | `/conferences/{slug}/program` | anyone: accepted talks, paginated |
| GET | `/conferences/{slug}/talks?status=&level=&format=&q=` | the organiser and reviewers |
| POST | `/conferences/{slug}/talks` | signed in, while the CFP is open |
| GET / PATCH / DELETE | `/talks/{id}` | the speaker (PATCH changes only the fields sent; DELETE works on drafts only) |
| POST / DELETE | `/talks/{id}/submission` | the speaker: submit a draft, or withdraw a submitted talk |
| GET / POST | `/talks/{id}/reviews` | reviewers (one review per talk); the organiser can read |
| POST | `/talks/{id}/decision` | the conference's organiser: `accepted` or `rejected` |

When a user may not see a record at all, the API returns `404` rather than `403`, so it doesn't reveal that the record exists.
