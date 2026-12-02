use app::mail::{ConfirmationReminder, SlotReleased, TalkAccepted};
use app::models::{Talk, TalkStatus};
use app::workflows::{ConfirmSpeaker, Outcome, Reply, replies};
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_speaker_who_confirms_is_on_the_programme(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let mail = mail::fake();

    let run = app.workflow(ConfirmSpeaker { talk_id: talk.id }).await;

    mail.assert_sent::<TalkAccepted>();
    run.assert_waiting_for(replies(talk.id));

    run.resume(replies(talk.id), Reply::Confirm)
        .await
        .assert_completed_with(Outcome::Confirmed);

    let talk = Talk::find_or_fail(talk.id).await?;
    assert_eq!(talk.status, TalkStatus::Confirmed);
    assert!(talk.confirmed_at.is_some());
    mail.assert_not_sent::<ConfirmationReminder>();

    Ok(())
}

#[laravel::test]
async fn a_silent_speaker_is_reminded_then_released(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let mail = mail::fake();

    let run = app.workflow(ConfirmSpeaker { talk_id: talk.id }).await;
    mail.assert_not_sent::<ConfirmationReminder>();

    app.travel(5.days().minutes(1));
    run.advance().await.assert_step_ran("email reminder");
    mail.assert_sent::<ConfirmationReminder>();
    run.assert_waiting_for(replies(talk.id));

    app.travel(2.days().minutes(1));
    run.advance().await.assert_completed_with(Outcome::Released);

    mail.assert_sent::<SlotReleased>();
    assert_eq!(Talk::find_or_fail(talk.id).await?.status, TalkStatus::Declined);

    Ok(())
}

#[laravel::test]
async fn a_speaker_can_still_decline_after_the_reminder(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let mail = mail::fake();

    let run = app.workflow(ConfirmSpeaker { talk_id: talk.id }).await;

    app.travel(5.days().minutes(1));
    run.advance().await;

    run.resume(replies(talk.id), Reply::Decline)
        .await
        .assert_completed_with(Outcome::Declined)
        .assert_step_not_ran("email slot released");

    assert_eq!(Talk::find_or_fail(talk.id).await?.status, TalkStatus::Declined);
    mail.assert_not_sent::<SlotReleased>();

    Ok(())
}
