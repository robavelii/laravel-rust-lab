use app::models::{Talk, TalkStatus, User};
use app::workflows::ConfirmSpeaker;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_speaker_confirms_through_the_api(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let _mail = mail::fake();

    ConfirmSpeaker { talk_id: talk.id }.start().await?;

    app.post(format!("/api/v1/talks/{}/confirmation", talk.id))
        .acting_as(&speaker)
        .json(json!({ "reply": "confirm" }))
        .await
        .assert_accepted();

    assert_eq!(Talk::find_or_fail(talk.id).await?.status, TalkStatus::Confirmed);

    Ok(())
}

#[laravel::test]
async fn replies_without_a_waiting_workflow_conflict(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;

    app.post(format!("/api/v1/talks/{}/confirmation", talk.id))
        .acting_as(&speaker)
        .json(json!({ "reply": "confirm" }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn only_the_speaker_of_an_accepted_talk_can_reply(app: Application) -> laravel::Result<()> {
    let accepted = Talk::factory().accepted().create().await?;
    let submitted = Talk::factory().submitted().create().await?;
    let stranger = User::factory().create().await?;
    let speaker = User::find_or_fail(submitted.speaker_id).await?;

    app.post(format!("/api/v1/talks/{}/confirmation", accepted.id))
        .acting_as(&stranger)
        .json(json!({ "reply": "confirm" }))
        .await
        .assert_not_found();

    app.post(format!("/api/v1/talks/{}/confirmation", submitted.id))
        .acting_as(&speaker)
        .json(json!({ "reply": "confirm" }))
        .await
        .assert_forbidden();

    app.post(format!("/api/v1/talks/{}/confirmation", accepted.id))
        .acting_as(&User::find_or_fail(accepted.speaker_id).await?)
        .json(json!({ "reply": "maybe" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["reply"]);

    Ok(())
}
