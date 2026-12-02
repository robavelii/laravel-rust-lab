use app::models::{Conference, Talk, TalkStatus, User};
use laravel::cache;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_organizer_can_accept_a_submitted_talk(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;

    app.post(format!("/api/v1/talks/{}/decision", talk.id))
        .acting_as(&organizer)
        .json(json!({ "decision": "accepted" }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "accepted" }));

    let talk = Talk::find_or_fail(talk.id).await?;
    assert_eq!(talk.status, TalkStatus::Accepted);
    assert!(talk.decided_at.is_some());

    Ok(())
}

#[laravel::test]
async fn other_organizers_cannot_decide(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let other = User::factory().organizer().create().await?;

    app.post(format!("/api/v1/talks/{}/decision", talk.id))
        .acting_as(&other)
        .json(json!({ "decision": "accepted" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn decisions_need_a_valid_choice_and_a_submitted_talk(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let submitted = Talk::factory().submitted().recycle(&conference).create().await?;
    let draft = Talk::factory().recycle(&conference).create().await?;

    app.post(format!("/api/v1/talks/{}/decision", submitted.id))
        .acting_as(&organizer)
        .json(json!({ "decision": "maybe" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["decision"]);

    app.post(format!("/api/v1/talks/{}/decision", draft.id))
        .acting_as(&organizer)
        .json(json!({ "decision": "rejected" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_decision_already_in_progress_gets_a_conflict(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let url = format!("/api/v1/talks/{}/decision", talk.id);
    let lock = cache::lock(&format!("talks.{}.decision", talk.id), 10.seconds())?;
    assert!(lock.acquire().await?);

    app.post(&url)
        .acting_as(&organizer)
        .json(json!({ "decision": "accepted" }))
        .await
        .assert_status(409);
    assert_eq!(Talk::find_or_fail(talk.id).await?.status, TalkStatus::Submitted);

    lock.release().await?;

    app.post(&url)
        .acting_as(&organizer)
        .json(json!({ "decision": "accepted" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn deciding_drops_the_cached_leaderboard(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let key = Conference::leaderboard_cache_key(conference.id);
    cache::put(&key, json!([]), 1.minutes()).await?;

    app.post(format!("/api/v1/talks/{}/decision", talk.id))
        .acting_as(&organizer)
        .json(json!({ "decision": "rejected" }))
        .await
        .assert_ok();

    assert!(!cache::has(&key).await?);

    Ok(())
}

#[laravel::test]
async fn racing_decisions_only_land_once(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let url = format!("/api/v1/talks/{}/decision", talk.id);
    let decide = |decision: &'static str| {
        app.post(&url)
            .acting_as(&organizer)
            .json(json!({ "decision": decision }))
    };

    let (accept, reject) = tokio::join!(decide("accepted"), decide("rejected"));
    let mut codes = [accept.status().as_u16(), reject.status().as_u16()];
    codes.sort();

    assert_eq!(codes[0], 200);
    assert!(matches!(codes[1], 403 | 409), "the loser got {}", codes[1]);

    Ok(())
}
