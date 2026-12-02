use laravel::db::{self, seeder};

use crate::models::{Conference, Talk, TalkStatus, User};

const USERS: usize = 10_000;
const REVIEWERS: usize = 500;
const ORGANIZERS: usize = 20;
const CONFERENCES: usize = 50;
const TALKS: usize = 100_000;

/// The benchmark data set: 10k users, 50 conferences, 100k talks and ~400k reviews.
#[seeder(without_events)]
pub async fn bench() -> laravel::Result<()> {
    User::factory().count(USERS - REVIEWERS - ORGANIZERS).insert().await?;
    User::factory().reviewer().count(REVIEWERS).insert().await?;
    User::factory().organizer().count(ORGANIZERS).insert().await?;

    let organizers = User::query()
        .filter(User::role.eq(crate::models::Role::Organizer))
        .get()
        .await?;
    let conferences = Conference::factory()
        .count(CONFERENCES)
        .recycle(&organizers)
        .create()
        .await?;

    let speakers = User::query()
        .filter(User::role.eq(crate::models::Role::Speaker))
        .get()
        .await?;

    // 40% accepted, 40% submitted, 20% still drafts...
    for chunk in 0..(TALKS / 10_000) {
        Talk::factory()
            .count(10_000)
            .recycle(&speakers)
            .recycle(&conferences)
            .sequence(move |talk, _, index| match (chunk * 10_000 + index) % 5 {
                0 | 1 => talk
                    .status(TalkStatus::Accepted)
                    .submitted_at(laravel::now())
                    .decided_at(laravel::now()),
                2 | 3 => talk.status(TalkStatus::Submitted).submitted_at(laravel::now()),
                _ => talk,
            })
            .insert()
            .await?;
    }

    // Five distinct reviewers per non-draft talk, chosen by stride so the unique index holds...
    db::query!(
        "WITH reviewers AS (
             SELECT id, row_number() OVER (ORDER BY id) - 1 AS n, count(*) OVER () AS total
             FROM users WHERE role = 'reviewer'
         )
         INSERT INTO reviews (talk_id, reviewer_id, score, comment, created_at, updated_at)
         SELECT t.id, r.id, 1 + (t.id * 7 + g) % 5, NULL, now(), now()
         FROM talks t
         CROSS JOIN generate_series(0, 4) AS g
         JOIN reviewers r ON r.n = (t.id * 7 + g * 97) % r.total
         WHERE t.status <> 'draft'"
    )
    .statement()
    .await?;

    db::query!(
        "UPDATE talks SET review_count = s.reviews, score_total = s.total
         FROM (SELECT talk_id, count(*) AS reviews, sum(score) AS total FROM reviews GROUP BY talk_id) s
         WHERE s.talk_id = talks.id"
    )
    .statement()
    .await?;

    db::query!("ANALYZE").statement().await?;

    Ok(())
}
