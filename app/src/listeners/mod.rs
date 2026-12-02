use laravel::event::{Event, listener};
use laravel::mail;
use laravel::model::Relation;
use laravel::notification;

use crate::events::{ReviewAdded, TalkDecided, TalkSubmitted};
use crate::jobs::RecalculateTalkScore;
use crate::mail::{SubmissionReceived, TalkRejected};
use crate::models::{Conference, Decision, Review, Talk};
use crate::notifications::NewReview;
use crate::workflows::{ConfirmSpeaker, replies};

#[listener(queued, name = "listeners.acknowledge_submission", tries = 3)]
pub async fn acknowledge_submission(event: Event<TalkSubmitted>) -> laravel::Result<()> {
    let talk = Talk::query()
        .with((Talk::speaker, Talk::conference))
        .find_or_fail(event.talk_id)
        .await?;

    mail::to(&*talk.speaker)
        .send(SubmissionReceived {
            speaker_name: talk.speaker.name.clone(),
            talk_title: talk.title.clone(),
            conference_name: talk.conference.name.clone(),
        })
        .await?;

    Ok(())
}

#[listener(queued, name = "listeners.tally_review")]
pub async fn tally_review(event: Event<ReviewAdded>) -> laravel::Result<()> {
    RecalculateTalkScore { talk_id: event.talk_id }.dispatch().await?;

    Ok(())
}

#[listener(queued, name = "listeners.notify_organizer_of_review", tries = 3)]
pub async fn notify_organizer_of_review(event: Event<ReviewAdded>) -> laravel::Result<()> {
    let review = Review::query()
        .with(Review::talk.with(Talk::conference.with(Conference::organizer)))
        .find_or_fail(event.review_id)
        .await?;

    notification::to(&*review.talk.conference.organizer)
        .send(NewReview {
            talk_title: review.talk.title.clone(),
            score: review.score,
        })
        .await?;

    Ok(())
}

#[listener(queued, name = "listeners.follow_up_decision", tries = 3)]
pub async fn follow_up_decision(event: Event<TalkDecided>) -> laravel::Result<()> {
    match event.decision {
        Decision::Accepted => {
            ConfirmSpeaker { talk_id: event.talk_id }
                .start()
                .unique(format!("talks.{}.confirm_speaker", event.talk_id))
                .claim(replies(event.talk_id))
                .attribute("talk", event.talk_id.to_string())
                .await?;
        }
        Decision::Rejected => {
            let talk = Talk::query()
                .with((Talk::speaker, Talk::conference))
                .find_or_fail(event.talk_id)
                .await?;

            mail::to(&*talk.speaker)
                .send(TalkRejected {
                    speaker_name: talk.speaker.name.clone(),
                    talk_title: talk.title.clone(),
                    conference_name: talk.conference.name.clone(),
                })
                .await?;
        }
    }

    Ok(())
}
