use laravel::mail::{Address, Mailable};
use serde::Serialize;

use crate::models::User;

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[derive(Mailable)]
#[mail(subject = "We received \"{talk_title}\"")]
pub struct SubmissionReceived {
    pub speaker_name: String,
    pub talk_title: String,
    pub conference_name: String,
}

#[derive(Mailable)]
#[mail(subject = "\"{talk_title}\" was accepted, please confirm")]
pub struct TalkAccepted {
    pub speaker_name: String,
    pub talk_title: String,
    pub conference_name: String,
    pub reply_days: i64,
}

#[derive(Mailable)]
#[mail(subject = "Reminder: please confirm \"{talk_title}\"")]
pub struct ConfirmationReminder {
    pub speaker_name: String,
    pub talk_title: String,
    pub conference_name: String,
    pub reply_days: i64,
}

#[derive(Mailable)]
#[mail(subject = "An update on \"{talk_title}\"")]
pub struct TalkRejected {
    pub speaker_name: String,
    pub talk_title: String,
    pub conference_name: String,
}

#[derive(Mailable)]
#[mail(subject = "We released your slot for \"{talk_title}\"")]
pub struct SlotReleased {
    pub speaker_name: String,
    pub talk_title: String,
    pub conference_name: String,
}

#[derive(Mailable)]
#[mail(subject = "New review: {score}/5 for \"{talk_title}\"")]
pub struct NewReviewEmail {
    pub organizer_name: String,
    pub talk_title: String,
    pub score: i16,
}

#[derive(Mailable)]
#[mail(subject = "The CFP for {conference_name} is closed")]
pub struct CfpClosedSummary {
    pub organizer_name: String,
    pub conference_name: String,
    pub expired_drafts: u64,
    pub submitted: u64,
}

#[derive(Serialize)]
pub struct DigestLine {
    pub conference_name: String,
    pub new_submissions: i64,
    pub awaiting_review: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your Podium digest")]
pub struct OrganizerDigest {
    pub organizer_name: String,
    pub lines: Vec<DigestLine>,
}
