use app::events::{ReviewAdded, TalkDecided, TalkSubmitted};
use app::listeners::{acknowledge_submission, follow_up_decision, notify_organizer_of_review, tally_review};
use app::mail::{SubmissionReceived, TalkRejected};
use app::models::{Conference, Decision, Review, Talk, User};
use app::notifications::NewReview;
use app::workflows::ConfirmSpeaker;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, notification, workflow};

#[laravel::test]
async fn speakers_get_a_receipt_for_their_submission(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let mail = mail::fake();

    app.listener(acknowledge_submission, TalkSubmitted { talk_id: talk.id })
        .await?;

    mail.assert_sent_where::<SubmissionReceived>(|sent| {
        sent.has_to(&speaker.email) && sent.mailable().talk_title == talk.title
    });

    Ok(())
}

#[laravel::test]
async fn new_reviews_are_tallied_and_reported(app: Application) -> laravel::Result<()> {
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let review = create!(Review::factory() { score: 2 }).recycle(&talk).await?;
    let event = || ReviewAdded {
        review_id: review.id,
        talk_id: talk.id,
    };

    app.listener(tally_review, event()).await?;
    assert_eq!(Talk::find_or_fail(talk.id).await?.review_count, 1);

    let notifications = notification::fake();
    app.listener(notify_organizer_of_review, event()).await?;
    notifications.assert_sent_to_where::<NewReview>(&organizer, |sent| sent.notification().score == 2);

    Ok(())
}

#[laravel::test]
async fn accepted_talks_start_the_confirmation_workflow(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().accepted().create().await?;
    let workflows = workflow::fake();

    app.listener(
        follow_up_decision,
        TalkDecided {
            talk_id: talk.id,
            decision: Decision::Accepted,
        },
    )
    .await?;

    workflows.assert_started_where::<ConfirmSpeaker>(|run| run.talk_id == talk.id);

    Ok(())
}

#[laravel::test]
async fn rejected_speakers_get_a_kind_email(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let mail = mail::fake();
    let workflows = workflow::fake();

    app.listener(
        follow_up_decision,
        TalkDecided {
            talk_id: talk.id,
            decision: Decision::Rejected,
        },
    )
    .await?;

    mail.assert_sent_where::<TalkRejected>(|sent| sent.has_to(&speaker.email));
    workflows.assert_nothing_started();

    Ok(())
}
