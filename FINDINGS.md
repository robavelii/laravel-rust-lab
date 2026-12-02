# Laravel Rust beta: findings

A running log of what we hit while building Podium on **laravel-rust 0.1.4** (CLI 0.3.0, Rust 1.100.1).
Each entry says what happened, what we did about it, and how much it matters.

Severity: 🟥 bug / blocker · 🟧 gap or sharp edge · 🟩 pleasant surprise

## Phase 1: core API

| # | Sev | Finding | Workaround / note |
|---|---|---|---|
| 1 | 🟧 | `Auth<User>::validate` (email + password check, no login) fails on an `api` route with no session and no request guard: *"can't authenticate the user: this route has no request guard and no session"*. It refuses even though validating credentials doesn't need a session. So the documented login path isn't usable for a token-issuing API endpoint. | Look the user up and use `hash::check` directly. When the account is missing, still run one bcrypt hash so the failure takes the same time (`src/http/handlers/auth_tokens.rs`). |
| 2 | 🟧 | No first-party API token system like Sanctum. The docs show a hand-rolled `RequestGuard` with a SHA-256 column. | Built `personal_access_tokens` with a hashed `token_hash` plus an `ApiTokens` guard (`src/http/guards.rs`). About 40 lines. |
| 3 | 🟧 | Reading a relationship that wasn't eager-loaded **panics at runtime** (`Post::comments isn't loaded`). "No silent lazy loading" is enforced at runtime, not at compile time. | Load explicitly (`with`, `load`) and cover each path with tests. |
| 4 | 🟧 | `laravel::abort(404)` *returns* an error rather than raising one. The compiler warns (`unused_must_use`), but it's an easy trap for anyone coming from PHP's `abort()`. | `return Err(laravel::abort(404))`, or the `abort!` macro. |
| 5 | 🟧 | `laravel::now()` returns a `ZonedDateTime`, while model timestamp columns are `Timestamp`. Comparing them needs `.timestamp()`. | Minor friction. |
| 6 | 🟧 | Serializing a model exposes every column unless it's marked `#[serde(skip)]`, so the public programme's speaker object shows `role` and `email_verified_at`. Secrets (password hash, remember token) are blocked at compile time, but ordinary columns aren't. | Email is `#[serde(skip)]` on `User`, and `/me` returns a dedicated `Profile` struct. A public-speaker DTO is a follow-up. |
| 7 | 🟧 | Cold `cargo build --release` takes **7 min 53 s** on a 4-core i7-7700, against 3 min 1 s on Laravel Cloud per their post. Incremental dev rebuilds take about 8 s. | Data point for scenario S8. |
| 8 | 🟩 | Most of the app **compiled on the first try**: models with enum and JSON columns, policies with async checks, fill structs, `Sometimes<T>` PATCH semantics, the nested `resource!`. Compile-time checks caught a wrong timestamp type before anything ran. | |
| 9 | 🟩 | `create!` won't compile if a required column is missing. Fill structs make mass-assignment safe by construction. `#[validate(authorize(..., route("talk")))]` runs the policy before validation. | |
| 10 | 🟩 | Test ergonomics are excellent. Each test gets an isolated, rolled-back database. `acting_as` works through request guards. The JSON assertions are rich. 31 feature tests run in about 4 s. | |
| 11 | 🟩 | The scaffold ships the version-matched docs inside the crate, plus agent skills (`.agents/skills`) and an `AGENTS.md`. Those docs answered every API question in this phase. | |
