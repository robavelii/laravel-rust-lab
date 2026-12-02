use laravel::auth::{Access, policy};
use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::features;
use crate::models::{Conference, Review, TalkVote, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Beginner,
    Intermediate,
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Talk,
    Workshop,
    Lightning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TalkStatus {
    Draft,
    Submitted,
    Accepted,
    Rejected,
    Withdrawn,
    Confirmed,
    Declined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Accepted,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SlidesStatus {
    Pending,
    Clean,
    Rejected,
    Published,
}

impl From<Decision> for TalkStatus {
    fn from(decision: Decision) -> Self {
        match decision {
            Decision::Accepted => TalkStatus::Accepted,
            Decision::Rejected => TalkStatus::Rejected,
        }
    }
}

#[model]
pub struct Talk {
    pub id: i64,
    pub conference_id: i64,
    pub speaker_id: i64,
    pub title: String,
    pub summary: String,
    pub level: Level,
    pub format: Format,
    #[default]
    pub status: TalkStatus,
    #[default]
    pub tags: Json<Vec<String>>,
    pub submitted_at: Option<Timestamp>,
    pub decided_at: Option<Timestamp>,
    #[default]
    #[serde(skip)]
    pub review_count: i32,
    #[default]
    #[serde(skip)]
    pub score_total: i32,
    pub confirmed_at: Option<Timestamp>,
    #[serde(skip)]
    pub slides_path: Option<String>,
    #[serde(skip)]
    pub slides_sha256: Option<String>,
    #[serde(skip)]
    pub slides_size: Option<i64>,
    #[serde(skip)]
    pub slides_status: Option<SlidesStatus>,
    #[serde(skip)]
    pub slides_uploaded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub conference: BelongsTo<Conference>,
    #[belongs_to]
    pub speaker: BelongsTo<User>,
    #[has_many]
    pub reviews: HasMany<Review>,
    #[has_many]
    pub votes: HasMany<TalkVote>,
}

impl Talk {
    /// Talks that appear on the public programme...
    pub fn is_on_program() -> laravel::db::Condition {
        Talk::status.is_in([TalkStatus::Accepted, TalkStatus::Confirmed])
    }

    pub fn average_score(&self) -> Option<f64> {
        (self.review_count > 0).then(|| f64::from(self.score_total) / f64::from(self.review_count))
    }

    pub fn is_by(&self, user: &User) -> bool {
        self.speaker_id == user.id
    }

    pub fn is_editable(&self) -> bool {
        matches!(self.status, TalkStatus::Draft | TalkStatus::Submitted)
    }

    async fn is_organized_by(&self, user: &User) -> laravel::Result<bool> {
        Conference::query()
            .filter(Conference::id.eq(self.conference_id) & Conference::organizer_id.eq(user.id))
            .exists()
            .await
    }
}

pub struct TalkPolicy;

#[policy]
impl TalkPolicy {
    pub async fn view(user: &User, talk: &Talk) -> laravel::Result<Access> {
        if talk.is_by(user) || user.is_reviewer() || talk.is_organized_by(user).await? {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }

    pub fn update(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.is_editable() {
            Access::allow()
        } else {
            Access::deny("A decided or withdrawn talk can no longer be edited.")
        }
    }

    pub fn delete(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.status == TalkStatus::Draft {
            Access::allow()
        } else {
            Access::deny("Only drafts can be deleted; withdraw a submitted talk instead.")
        }
    }

    pub fn submit(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.status == TalkStatus::Draft {
            Access::allow()
        } else {
            Access::deny("Only drafts can be submitted.")
        }
    }

    pub fn withdraw(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.status == TalkStatus::Submitted {
            Access::allow()
        } else {
            Access::deny("Only submitted talks can be withdrawn.")
        }
    }

    pub fn review(user: &User, talk: &Talk) -> Access {
        if !user.is_reviewer() {
            return Access::deny("Only reviewers can review talks.");
        }

        if talk.is_by(user) {
            return Access::deny("You cannot review your own talk.");
        }

        if talk.status == TalkStatus::Submitted {
            Access::allow()
        } else {
            Access::deny("Only submitted talks can be reviewed.")
        }
    }

    pub fn confirm(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.status == TalkStatus::Accepted {
            Access::allow()
        } else {
            Access::deny("Only accepted talks can be confirmed or declined.")
        }
    }

    /// Anyone signed in may upvote a programme talk, but only while public voting is on...
    pub async fn vote(_user: &User, talk: &Talk) -> laravel::Result<Access> {
        if !matches!(talk.status, TalkStatus::Accepted | TalkStatus::Confirmed) {
            return Ok(Access::deny_as_not_found());
        }

        let conference = Conference::find_or_fail(talk.conference_id).await?;

        if conference.features().active(features::public_voting).await? {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }

    pub fn upload_slides(user: &User, talk: &Talk) -> Access {
        if !talk.is_by(user) {
            return Access::deny_as_not_found();
        }

        if talk.is_editable() || talk.status == TalkStatus::Accepted || talk.status == TalkStatus::Confirmed {
            Access::allow()
        } else {
            Access::deny("Slides can't be uploaded for a withdrawn, rejected or declined talk.")
        }
    }

    pub async fn view_reviews(user: &User, talk: &Talk) -> laravel::Result<bool> {
        Ok(user.is_reviewer() || talk.is_organized_by(user).await?)
    }

    pub async fn decide(user: &User, talk: &Talk) -> laravel::Result<Access> {
        if !talk.is_organized_by(user).await? {
            return Ok(Access::deny_as_not_found());
        }

        if talk.status == TalkStatus::Submitted {
            Ok(Access::allow())
        } else {
            Ok(Access::deny("Only submitted talks can be decided."))
        }
    }
}

#[factory(Talk)]
pub struct TalkFactory;

impl TalkFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Talk> {
        let level = *fake.pick(&[Level::Beginner, Level::Intermediate, Level::Advanced]);
        let format = *fake.pick(&[Format::Talk, Format::Workshop, Format::Lightning]);
        let tags = Json(vec![fake.word(), fake.word()]);

        create!(Talk {
            conference: Conference::factory(),
            speaker: User::factory(),
            title: fake.sentence(),
            summary: fake.paragraph(),
            level,
            format,
            tags,
        })
    }

    pub fn submitted(self) -> Self {
        self.state(|talk, _| talk.status(TalkStatus::Submitted).submitted_at(laravel::now()))
    }

    pub fn accepted(self) -> Self {
        self.state(|talk, _| {
            talk.status(TalkStatus::Accepted)
                .submitted_at(laravel::now())
                .decided_at(laravel::now())
        })
    }
}
