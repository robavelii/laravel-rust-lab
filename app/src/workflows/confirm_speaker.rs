use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::Queueable;
use laravel::workflow::{Run, Token, workflow};
use serde::{Deserialize, Serialize};

use crate::mail::{ConfirmationReminder, SlotReleased, TalkAccepted};
use crate::models::{Talk, TalkStatus};

pub const FIRST_WAIT_DAYS: i64 = 5;
pub const SECOND_WAIT_DAYS: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Confirm,
    Decline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Confirmed,
    Declined,
    Released,
}

/// The inbox the speaker's replies arrive on, shared by the workflow and the HTTP handler.
pub fn replies(talk_id: i64) -> Token<Reply> {
    Token::new(format!("talks.{talk_id}.confirmation"))
}

/// After acceptance: ask the speaker to confirm, remind them once, then release the slot.
#[derive(Queueable)]
pub struct ConfirmSpeaker {
    pub talk_id: i64,
}

#[workflow(name = "talks.confirm_speaker")]
impl ConfirmSpeaker {
    async fn handle(self, run: &Run) -> laravel::Result<Outcome> {
        let mut inbox = run.inbox_for(replies(self.talk_id));

        run.step("email acceptance", self.email(Email::Accepted)).await?;
        run.set_attribute("phase", "awaiting reply");

        let mut reply = inbox.next().timeout(FIRST_WAIT_DAYS.days()).await?;

        if reply.is_none() {
            run.step("email reminder", self.email(Email::Reminder)).await?;
            run.set_attribute("phase", "reminded");

            reply = inbox.next().timeout(SECOND_WAIT_DAYS.days()).await?;
        }

        let outcome = match reply {
            Some(Reply::Confirm) => Outcome::Confirmed,
            Some(Reply::Decline) => Outcome::Declined,
            None => Outcome::Released,
        };

        run.step("record outcome", self.record(outcome)).await?;

        if outcome == Outcome::Released {
            run.step("email slot released", self.email(Email::Released)).await?;
        }

        run.set_attribute("phase", "done");

        Ok(outcome)
    }
}

#[derive(Clone, Copy)]
enum Email {
    Accepted,
    Reminder,
    Released,
}

impl ConfirmSpeaker {
    async fn email(&self, email: Email) -> laravel::Result<()> {
        let talk = Talk::query()
            .with((Talk::speaker, Talk::conference))
            .find_or_fail(self.talk_id)
            .await?;

        let to = mail::to(&*talk.speaker);
        let speaker_name = talk.speaker.name.clone();
        let talk_title = talk.title.clone();
        let conference_name = talk.conference.name.clone();

        match email {
            Email::Accepted => {
                to.send(TalkAccepted {
                    speaker_name,
                    talk_title,
                    conference_name,
                    reply_days: FIRST_WAIT_DAYS,
                })
                .await?
            }
            Email::Reminder => {
                to.send(ConfirmationReminder {
                    speaker_name,
                    talk_title,
                    conference_name,
                    reply_days: SECOND_WAIT_DAYS,
                })
                .await?
            }
            Email::Released => {
                to.send(SlotReleased {
                    speaker_name,
                    talk_title,
                    conference_name,
                })
                .await?
            }
        };

        Ok(())
    }

    async fn record(&self, outcome: Outcome) -> laravel::Result<()> {
        let mut talk = Talk::find_or_fail(self.talk_id).await?;

        match outcome {
            Outcome::Confirmed => {
                update!(talk {
                    status: TalkStatus::Confirmed,
                    confirmed_at: laravel::now()
                })
                .await?
            }
            Outcome::Declined | Outcome::Released => {
                update!(talk {
                    status: TalkStatus::Declined
                })
                .await?
            }
        };

        Ok(())
    }
}
