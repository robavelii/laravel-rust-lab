mod bench;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Conference, Review, Talk, User};

pub use bench::bench;

/// A small, readable data set for poking at the API locally.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let organizer = create!(User::factory().organizer() {
        name: "Olive Organizer",
        email: "organizer@example.com",
    })
    .await?;

    let reviewers = User::factory().reviewer().count(3).create().await?;

    let speaker = create!(User::factory() {
        name: "Sam Speaker",
        email: "speaker@example.com",
    })
    .await?;

    let conference = create!(Conference::factory() {
        name: "RustConf Addis",
        slug: "rustconf-addis",
    })
    .recycle(&organizer)
    .await?;

    Talk::factory()
        .count(3)
        .recycle(&speaker)
        .recycle(&conference)
        .create()
        .await?;
    Talk::factory()
        .accepted()
        .count(5)
        .recycle(&conference)
        .create()
        .await?;

    let submitted = Talk::factory()
        .submitted()
        .count(6)
        .recycle(&conference)
        .create()
        .await?;

    for talk in &submitted {
        for reviewer in &reviewers {
            create!(Review::factory() {}).recycle(talk).recycle(reviewer).await?;
        }
    }

    Ok(())
}
