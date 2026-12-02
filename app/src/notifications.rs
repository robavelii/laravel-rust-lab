use laravel::mail::{Address, Mailable};
use laravel::notification::ReceivesMail;

use crate::mail::NewReviewEmail;
use crate::models::User;

impl ReceivesMail for User {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::from(self))
    }
}

pub struct NewReview {
    pub talk_title: String,
    pub score: i16,
}

#[laravel::notification]
impl NewReview {
    fn mail(&self, organizer: &User) -> impl Mailable {
        NewReviewEmail {
            organizer_name: organizer.name.clone(),
            talk_title: self.talk_title.clone(),
            score: self.score,
        }
    }
}
