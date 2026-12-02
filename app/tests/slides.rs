use app::jobs::{PublishSlides, ScanSlides, looks_like_pdf};
use app::models::{Conference, SlidesStatus, Talk, User};
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::{queue, storage};
use sha2::{Digest, Sha256};

const DECK: &[u8] = b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R >> endobj
trailer << /Root 1 0 R >>
%%EOF
";

fn deck() -> Attachment {
    Attachment::from_data(DECK.to_vec(), "deck.pdf")
}

async fn talk_with_slides(path: &str, status: SlidesStatus) -> laravel::Result<Talk> {
    let mut talk = Talk::factory().submitted().create().await?;

    update!(talk {
        slides_path: path,
        slides_sha256: "0".repeat(64),
        slides_size: DECK.len() as i64,
        slides_status: status,
        slides_uploaded_at: laravel::now(),
    })
    .await?;

    Ok(talk)
}

#[laravel::test]
async fn speakers_upload_slides_that_are_then_scanned_and_published(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let queue = queue::fake();
    let talk = Talk::factory().submitted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let sha256 = hex::encode(Sha256::digest(DECK));

    app.post(format!("/api/v1/talks/{}/slides", talk.id))
        .acting_as(&speaker)
        .attach("slides", deck())
        .await
        .assert_created()
        .assert_json(json!({ "sha256": sha256, "size": DECK.len(), "status": "pending", "download_url": null }));

    let path = format!("talks/{}/slides/{sha256}.pdf", talk.id);
    disk.assert_contents(&path, DECK).await;

    let talk = Talk::find_or_fail(talk.id).await?;
    assert_eq!(talk.slides_path.as_deref(), Some(path.as_str()));
    assert_eq!(talk.slides_status, Some(SlidesStatus::Pending));

    queue.assert_chained::<(ScanSlides, PublishSlides)>();

    Ok(())
}

#[laravel::test]
async fn published_slides_come_with_a_download_link(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let conference = Conference::factory().create().await?;
    let organizer = User::find_or_fail(conference.organizer_id).await?;
    let talk = Talk::factory().submitted().recycle(&conference).create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let reviewer = User::factory().reviewer().create().await?;

    app.post(format!("/api/v1/talks/{}/slides", talk.id))
        .acting_as(&speaker)
        .attach("slides", deck())
        .await
        .assert_created();

    for user in [&speaker, &organizer, &reviewer] {
        let response = app
            .get(format!("/api/v1/talks/{}/slides", talk.id))
            .acting_as(user)
            .await;

        response.assert_ok().assert_json(json!({ "status": "published" }));
        assert!(
            response.json()["download_url"]
                .as_str()
                .is_some_and(|url| url.contains("expires"))
        );
    }

    Ok(())
}

#[laravel::test]
async fn only_the_speaker_may_upload(app: Application) -> laravel::Result<()> {
    let talk = Talk::factory().submitted().create().await?;
    let reviewer = User::factory().reviewer().create().await?;
    let url = format!("/api/v1/talks/{}/slides", talk.id);

    app.post(&url).attach("slides", deck()).await.assert_unauthorized();

    app.post(&url)
        .acting_as(&reviewer)
        .attach("slides", deck())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn uploads_must_be_pdfs_of_at_most_ten_megabytes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let talk = Talk::factory().submitted().create().await?;
    let speaker = User::find_or_fail(talk.speaker_id).await?;
    let url = format!("/api/v1/talks/{}/slides", talk.id);
    let mut oversized = b"%PDF-1.4\n".to_vec();
    oversized.resize(10 * 1024 * 1024 + 1, b' ');

    for attachment in [
        Attachment::from_data(b"just some notes".to_vec(), "deck.pdf"),
        Attachment::fake_image("deck.png", 64, 64),
        Attachment::from_data(oversized, "deck.pdf"),
    ] {
        app.post(&url)
            .acting_as(&speaker)
            .attach("slides", attachment)
            .await
            .assert_unprocessable()
            .assert_invalid(&["slides"]);
    }

    app.post(&url)
        .acting_as(&speaker)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slides"]);

    Ok(())
}

#[laravel::test]
async fn slides_are_private_to_the_speaker_and_the_programme_committee(app: Application) -> laravel::Result<()> {
    let talk = talk_with_slides("talks/1/slides/deck.pdf", SlidesStatus::Clean).await?;
    let stranger = User::factory().create().await?;
    let url = format!("/api/v1/talks/{}/slides", talk.id);

    app.get(&url).await.assert_unauthorized();
    app.get(&url).acting_as(&stranger).await.assert_not_found();

    let without_slides = Talk::factory().submitted().create().await?;
    let speaker = User::find_or_fail(without_slides.speaker_id).await?;
    app.get(format!("/api/v1/talks/{}/slides", without_slides.id))
        .acting_as(&speaker)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_scan_rejects_files_that_are_not_whole_pdfs(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let truncated = &DECK[..DECK.len() - 7];
    disk.put("good.pdf", DECK).await?;
    disk.put("truncated.pdf", truncated).await?;
    let good = talk_with_slides("good.pdf", SlidesStatus::Pending).await?;
    let bad = talk_with_slides("truncated.pdf", SlidesStatus::Pending).await?;

    for talk in [&good, &bad] {
        let path = talk.slides_path.clone().unwrap();
        app.job(ScanSlides { talk_id: talk.id, path }).await.assert_succeeded();
    }

    assert_eq!(
        Talk::find_or_fail(good.id).await?.slides_status,
        Some(SlidesStatus::Clean)
    );
    assert_eq!(
        Talk::find_or_fail(bad.id).await?.slides_status,
        Some(SlidesStatus::Rejected)
    );
    assert!(!looks_like_pdf(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn only_clean_slides_are_published(app: Application) -> laravel::Result<()> {
    let clean = talk_with_slides("clean.pdf", SlidesStatus::Clean).await?;
    let rejected = talk_with_slides("rejected.pdf", SlidesStatus::Rejected).await?;

    for talk in [&clean, &rejected] {
        let path = talk.slides_path.clone().unwrap();
        app.job(PublishSlides { talk_id: talk.id, path })
            .await
            .assert_succeeded();
    }

    assert_eq!(
        Talk::find_or_fail(clean.id).await?.slides_status,
        Some(SlidesStatus::Published)
    );
    assert_eq!(
        Talk::find_or_fail(rejected.id).await?.slides_status,
        Some(SlidesStatus::Rejected)
    );

    Ok(())
}

#[laravel::test]
async fn jobs_for_a_replaced_upload_do_nothing(app: Application) -> laravel::Result<()> {
    let talk = talk_with_slides("newer.pdf", SlidesStatus::Clean).await?;

    app.job(PublishSlides {
        talk_id: talk.id,
        path: "older.pdf".into(),
    })
    .await
    .assert_succeeded();

    assert_eq!(
        Talk::find_or_fail(talk.id).await?.slides_status,
        Some(SlidesStatus::Clean)
    );

    Ok(())
}
