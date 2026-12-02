use app::models::{Conference, Talk, TalkStatus, User};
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
