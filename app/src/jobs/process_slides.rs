use laravel::model::update;
use laravel::queue::{self, Queueable, job};
use laravel::{storage, task};

use crate::models::{SlidesStatus, Talk};

pub const SLIDES_DISK: &str = "s3";

const MAX_SLIDES_BYTES: u64 = 10 * 1024 * 1024;

/// Checks a fresh upload, then makes it downloadable if it passed...
pub async fn process_slides(talk: &Talk) -> laravel::Result<()> {
    let Some(path) = talk.slides_path.clone() else {
        return Ok(());
    };

    queue::chain((
        ScanSlides {
            talk_id: talk.id,
            path: path.clone(),
        },
        PublishSlides { talk_id: talk.id, path },
    ))
    .await?;

    Ok(())
}

/// A cheap sanity check, not a malware scan: PDF magic bytes up front and an end-of-file
/// marker in the trailer...
pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    let trailer = &bytes[bytes.len().saturating_sub(1024)..];

    bytes.starts_with(b"%PDF-") && trailer.windows(5).any(|window| window == b"%%EOF")
}

#[derive(Queueable)]
pub struct ScanSlides {
    pub talk_id: i64,
    pub path: String,
}

#[job(name = "slides.scan", tries = 3, backoff = 10.seconds())]
impl ScanSlides {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut talk) = current_upload(self.talk_id, &self.path).await? else {
            return Ok(());
        };

        let pdf = storage::disk(SLIDES_DISK)?
            .get_with_limit(&self.path, MAX_SLIDES_BYTES)
            .await?;
        let clean = task::spawn_blocking(move || looks_like_pdf(&pdf)).await?;

        update!(talk {
            slides_status: if clean {
                SlidesStatus::Clean
            } else {
                SlidesStatus::Rejected
            },
        })
        .await?;

        Ok(())
    }
}

#[derive(Queueable)]
pub struct PublishSlides {
    pub talk_id: i64,
    pub path: String,
}

#[job(name = "slides.publish", tries = 3)]
impl PublishSlides {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut talk) = current_upload(self.talk_id, &self.path).await? else {
            return Ok(());
        };

        if talk.slides_status == Some(SlidesStatus::Clean) {
            update!(talk {
                slides_status: SlidesStatus::Published
            })
            .await?;
        }

        Ok(())
    }
}

/// The talk, unless a newer upload has replaced the one this job was queued for...
async fn current_upload(talk_id: i64, path: &str) -> laravel::Result<Option<Talk>> {
    Ok(Talk::find(talk_id)
        .await?
        .filter(|talk| talk.slides_path.as_deref() == Some(path)))
}
