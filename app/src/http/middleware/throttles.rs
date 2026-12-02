use laravel::config::Section;
use laravel::http::middleware::Throttle;
use laravel::http::{Middleware, Next, middleware};
use laravel::prelude::*;

use crate::config::limits::RateLimits;

/// Drafting and submitting talks share one per-speaker bucket...
#[middleware]
pub async fn throttle_submissions(
    limits: Section<RateLimits>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    throttle("submissions", limits.submissions_per_minute, request, next).await
}

#[middleware]
pub async fn throttle_reviews(limits: Section<RateLimits>, request: Request, next: Next) -> laravel::Result<Response> {
    throttle("reviews", limits.reviews_per_minute, request, next).await
}

async fn throttle(bucket: &str, per_minute: u32, request: Request, next: Next) -> laravel::Result<Response> {
    if per_minute == 0 {
        return Ok(next.run(request).await);
    }

    Throttle::per_minute(per_minute)
        .bucket(bucket)
        .handle(request, next)
        .await
}
