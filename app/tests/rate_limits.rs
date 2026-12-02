use app::models::{Conference, Talk, User};
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;

fn new_talk() -> serde_json::Value {
    json!({
        "title": "Backpressure without tears",
        "summary": "Bounded channels in practice.",
        "level": "beginner",
        "format": "talk",
    })
}

fn unlimited() -> Application {
    app::testing::configure()
        .with_env("PODIUM_SUBMISSION_LIMIT_PER_MINUTE", "0")
        .create()
}

fn two_reviews_a_minute() -> Application {
    app::testing::configure()
        .with_env("PODIUM_REVIEW_LIMIT_PER_MINUTE", "2")
        .create()
}

#[laravel::test]
async fn speakers_may_draft_five_talks_a_minute(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().create().await?;
    let url = format!("/api/v1/conferences/{}/talks", conference.slug);

    for _ in 0..5 {
        app.post(&url)
            .acting_as(&speaker)
            .json(new_talk())
            .await
            .assert_created();
    }

    app.post(&url)
        .acting_as(&speaker)
        .json(new_talk())
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after")
        .assert_header("x-ratelimit-remaining", "0")
        .assert_error::<TooManyAttempts>();

    app.assert_database_count("talks", 5).await;

    app.travel(1.minutes());

    app.post(&url)
        .acting_as(&speaker)
        .json(new_talk())
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn the_submission_limit_is_per_speaker(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let other = User::factory().create().await?;
    let conference = Conference::factory().create().await?;
    let url = format!("/api/v1/conferences/{}/talks", conference.slug);

    for _ in 0..5 {
        app.post(&url)
            .acting_as(&speaker)
            .json(new_talk())
            .await
            .assert_created();
    }

    app.post(&url)
        .acting_as(&speaker)
        .json(new_talk())
        .await
        .assert_too_many_requests();
    app.post(&url).acting_as(&other).json(new_talk()).await.assert_created();

    Ok(())
}

#[laravel::test]
async fn drafting_and_submitting_share_one_budget(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().create().await?;
    let draft = Talk::factory().recycle(&conference).recycle(&speaker).create().await?;
    let url = format!("/api/v1/conferences/{}/talks", conference.slug);

    for _ in 0..5 {
        app.post(&url)
            .acting_as(&speaker)
            .json(new_talk())
            .await
            .assert_created();
    }

    app.post(format!("/api/v1/talks/{}/submission", draft.id))
        .acting_as(&speaker)
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test(app = unlimited)]
async fn a_limit_of_zero_turns_the_submission_limit_off(app: Application) -> laravel::Result<()> {
    let speaker = User::factory().create().await?;
    let conference = Conference::factory().create().await?;
    let url = format!("/api/v1/conferences/{}/talks", conference.slug);

    for _ in 0..12 {
        app.post(&url)
            .acting_as(&speaker)
            .json(new_talk())
            .await
            .assert_created()
            .assert_header_missing("x-ratelimit-limit");
    }

    Ok(())
}

#[laravel::test(app = two_reviews_a_minute)]
async fn reviewers_are_throttled_by_the_configured_limit(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().reviewer().create().await?;
    let talks = Talk::factory().submitted().count(3).create().await?;

    for talk in &talks[..2] {
        app.post(format!("/api/v1/talks/{}/reviews", talk.id))
            .acting_as(&reviewer)
            .json(json!({ "score": 4 }))
            .await
            .assert_created()
            .assert_header("x-ratelimit-limit", "2");
    }

    app.post(format!("/api/v1/talks/{}/reviews", talks[2].id))
        .acting_as(&reviewer)
        .json(json!({ "score": 4 }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    app.assert_database_count("reviews", 2).await;

    Ok(())
}
