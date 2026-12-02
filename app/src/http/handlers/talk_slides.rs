use std::io::Read;
use std::path::PathBuf;

use laravel::http::{Created, UploadedFile};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{storage, task};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::jobs::{SLIDES_DISK, process_slides};
use crate::models::{SlidesStatus, Talk, TalkPolicy, User};

#[laravel::input]
#[validate(authorize(TalkPolicy::upload_slides, route("talk")))]
pub struct NewSlides {
    #[validate(required, mimes("pdf"), max_kilobytes(10240))]
    pub slides: UploadedFile,
}

#[derive(Serialize)]
pub struct Slides {
    sha256: String,
    size: i64,
    status: SlidesStatus,
    uploaded_at: Timestamp,
    download_url: Option<String>,
    download_url_expires_at: Option<Timestamp>,
}

pub async fn show(Authenticated(user): Authenticated<User>, talk: Talk) -> laravel::Result<Json<Slides>> {
    user.authorize(TalkPolicy::view, &talk).await?;

    let Some(slides) = Slides::of(&talk) else {
        return Err(laravel::abort(404));
    };

    Ok(Json(slides.with_download_url(&talk).await?))
}

pub async fn store(mut talk: Talk, Valid(input): Valid<NewSlides>) -> laravel::Result<Created<Slides>> {
    let sha256 = sha256_of(input.slides.path().to_owned()).await?;

    // Content-addressed, so a re-upload of the same deck lands on the same object...
    let path = input
        .slides
        .store_as(format!("talks/{}/slides", talk.id), format!("{sha256}.pdf"))
        .disk(SLIDES_DISK)
        .await?;

    update!(talk {
        slides_path: path,
        slides_sha256: sha256,
        slides_size: input.slides.size() as i64,
        slides_status: SlidesStatus::Pending,
        slides_uploaded_at: laravel::now(),
    })
    .await?;

    process_slides(&talk).await?;

    Slides::of(&talk).map(Created).ok_or_else(|| laravel::abort(500))
}

impl Slides {
    fn of(talk: &Talk) -> Option<Self> {
        Some(Self {
            sha256: talk.slides_sha256.clone()?,
            size: talk.slides_size?,
            status: talk.slides_status?,
            uploaded_at: talk.slides_uploaded_at?,
            download_url: None,
            download_url_expires_at: None,
        })
    }

    /// Presigned URLs expire, so mint a fresh one per request rather than storing it...
    async fn with_download_url(mut self, talk: &Talk) -> laravel::Result<Self> {
        if let (SlidesStatus::Published, Some(path)) = (self.status, &talk.slides_path) {
            let lifetime = 15.minutes();
            self.download_url = Some(storage::disk(SLIDES_DISK)?.temporary_url(path, lifetime).await?);
            self.download_url_expires_at = Some((laravel::now() + lifetime).timestamp());
        }

        Ok(self)
    }
}

async fn sha256_of(path: PathBuf) -> laravel::Result<String> {
    let digest = task::spawn_blocking(move || -> std::io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];

        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }

        Ok(hex::encode(hasher.finalize()))
    })
    .await??;

    Ok(digest)
}
