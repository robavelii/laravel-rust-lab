use app::events::ScoreUpdated;
use app::jobs::RecalculateTalkScore;
use app::models::{Conference, PersonalAccessToken, Review, Talk, User};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;

/// Channel auth signs grants with the Reverb secret, and answers `403` on the `log` and
/// `discard` connections, so these tests need Reverb credentials...
fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "podium-test"),
            ("REVERB_APP_KEY", "podium-test-key"),
            ("REVERB_APP_SECRET", "podium-test-secret"),
        ])
        .create()
}

fn subscription(conference_id: i64) -> serde_json::Value {
    json!({ "socket_id": "1234.5678", "channel_name": format!("private-conference.{conference_id}") })
}

#[laravel::test(app = app_with_reverb)]
async fn the_organizer_and_reviewers_may_join_the_conference_channel(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let reviewer = User::factory().reviewer().create().await?;

    for user in [&organizer, &reviewer] {
        let response = app
            .post("/api/v1/broadcasting/auth")
            .acting_as(user)
            .json(subscription(conference.id))
            .await;

        response.assert_ok();
        assert!(
            response.json()["auth"]
                .as_str()
                .unwrap()
                .starts_with("podium-test-key:")
        );
    }

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn api_tokens_authorize_channel_subscriptions(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let (_, token) = PersonalAccessToken::issue(&organizer, "echo").await?;

    app.post("/api/v1/broadcasting/auth")
        .token(&token)
        .json(subscription(conference.id))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn the_web_endpoint_ignores_api_tokens(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let (_, token) = PersonalAccessToken::issue(&organizer, "echo").await?;

    // The framework's own endpoint lives in the web group, where only the session guard counts...
    app.post("/broadcasting/auth")
        .token(&token)
        .json(subscription(conference.id))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn speakers_and_other_organizers_are_refused(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let speaker = User::factory().create().await?;
    let other_organizer = User::factory().organizer().create().await?;

    for user in [&speaker, &other_organizer] {
        app.post("/api/v1/broadcasting/auth")
            .acting_as(user)
            .json(subscription(conference.id))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn guests_and_unknown_channels_are_refused(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let reviewer = User::factory().reviewer().create().await?;

    app.post("/api/v1/broadcasting/auth")
        .json(subscription(conference.id))
        .await
        .assert_unauthorized();

    app.post("/api/v1/broadcasting/auth")
        .acting_as(&reviewer)
        .json(subscription(conference.id + 1000))
        .await
        .assert_forbidden();

    app.post("/api/v1/broadcasting/auth")
        .acting_as(&reviewer)
        .json(json!({ "socket_id": "1234.5678", "channel_name": "private-talks.1" }))
        .await
        .assert_forbidden();

    app.post("/api/v1/broadcasting/auth")
        .acting_as(&reviewer)
        .json(json!({ "channel_name": format!("private-conference.{}", conference.id) }))
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn recalculating_a_score_broadcasts_it_to_the_conference(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    create!(Review::factory() { score: 5 }).recycle(&talk).await?;
    create!(Review::factory() { score: 4 }).recycle(&talk).await?;
    let broadcasts = broadcast::fake();

    app.job(RecalculateTalkScore { talk_id: talk.id })
        .await
        .assert_succeeded();

    let channel = format!("private-conference.{}", talk.conference_id);
    broadcasts.assert_broadcasted_times::<ScoreUpdated>(1);
    broadcasts.assert_broadcasted_where::<ScoreUpdated>(|event| {
        event.channels == [channel.as_str()]
            && event.payload == json!({ "talk_id": talk.id, "review_count": 2, "average_score": 4.5 })
    });

    Ok(())
}

#[laravel::test]
async fn a_new_review_ends_in_a_score_broadcast(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let broadcasts = broadcast::fake();

    app.post(format!("/api/v1/talks/{}/reviews", talk.id))
        .acting_as(&reviewer)
        .json(json!({ "score": 3 }))
        .await
        .assert_created();

    broadcasts.assert_broadcasted_where::<ScoreUpdated>(|event| {
        event.payload["talk_id"] == talk.id && event.payload["review_count"] == 1
    });

    Ok(())
}
