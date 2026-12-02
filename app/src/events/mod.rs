use laravel::event::Event;
use laravel::queue::Queueable;

use crate::models::Decision;

#[derive(Event, Queueable)]
pub struct TalkSubmitted {
    pub talk_id: i64,
}

#[derive(Event, Queueable)]
pub struct ReviewAdded {
    pub review_id: i64,
    pub talk_id: i64,
}

#[derive(Event, Queueable)]
pub struct TalkDecided {
    pub talk_id: i64,
    pub decision: Decision,
}
