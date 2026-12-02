use app::events::{ReviewAdded, TalkDecided, TalkSubmitted};
use app::models::{Conference, Decision, Talk, User};
use laravel::event;
use laravel::testing::prelude::*;

#[laravel::test]
async fn submitting_a_talk_announces_it(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let events = event::fake();

    app.post(format!("/api/v1/talks/{}/submission", talk.id))
        .acting_as(&speaker)
        .await
        .assert_ok();

    events.assert_dispatched_where::<TalkSubmitted>(|event| event.talk_id == talk.id);

    Ok(())
}

#[laravel::test]
async fn reviewing_and_deciding_announce_themselves(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let events = event::fake();

    app.post(format!("/api/v1/talks/{}/reviews", talk.id))
        .acting_as(&reviewer)
        .json(json!({ "score": 4 }))
        .await
        .assert_created();

    app.post(format!("/api/v1/talks/{}/decision", talk.id))
        .acting_as(&organizer)
        .json(json!({ "decision": "accepted" }))
        .await
        .assert_ok();

    events.assert_dispatched_where::<ReviewAdded>(|event| event.talk_id == talk.id);
    events.assert_dispatched_where::<TalkDecided>(|event| {
        event.talk_id == talk.id && event.decision == Decision::Accepted
    });

    Ok(())
}
