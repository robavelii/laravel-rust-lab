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

/// Pushed to the conference's organizer and reviewers once a talk's aggregates change...
#[derive(Event)]
#[event(broadcast(private = "conference.{conference_id}"))]
pub struct ScoreUpdated {
    #[event(skip)]
    pub conference_id: i64,
    pub talk_id: i64,
    pub review_count: i32,
    pub average_score: Option<f64>,
}
