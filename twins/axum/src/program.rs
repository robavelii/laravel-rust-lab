use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, RawQuery, State};
use axum::http::header::HOST;
use axum::http::{HeaderMap, Uri};
use serde::Serialize;
use sqlx::types::Json as JsonColumn;

use crate::AppState;
use crate::error::AppError;

const PER_PAGE: u64 = 20;
/// Pages past this are clamped, as Laravel Rust's paginator does.
const MAX_PAGE: u64 = u32::MAX as u64;
const ON_EACH_SIDE: u64 = 3;

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Speaker {
    id: i64,
    name: String,
    bio: Option<String>,
}

#[derive(sqlx::FromRow)]
struct TalkRow {
    id: i64,
    speaker_id: i64,
    title: String,
    summary: String,
    level: String,
    format: String,
    tags: JsonColumn<Vec<String>>,
}

#[derive(Serialize)]
pub struct ProgramTalk {
    id: i64,
    title: String,
    summary: String,
    level: String,
    format: String,
    tags: Vec<String>,
    speaker: Option<Speaker>,
}

/// `GET /api/v1/conferences/{slug}/program?page=N`: accepted talks, newest first, 20 a page.
pub async fn index(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    RawQuery(query): RawQuery,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Json<Page<ProgramTalk>>, AppError> {
    let conference_id: i64 = sqlx::query_scalar("SELECT id FROM conferences WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)?;

    let current = page_number(query.as_deref());
    let total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM talks WHERE conference_id = $1 AND status IN ('accepted', 'confirmed')",
    )
    .bind(conference_id)
    .fetch_one(&state.db)
    .await?;

    let rows: Vec<TalkRow> = if total > 0 {
        sqlx::query_as(
            "SELECT id, speaker_id, title, summary, level, format, tags
             FROM talks
             WHERE conference_id = $1 AND status IN ('accepted', 'confirmed')
             ORDER BY id DESC
             LIMIT $2 OFFSET $3",
        )
        .bind(conference_id)
        .bind(PER_PAGE as i64)
        .bind(((current - 1) * PER_PAGE) as i64)
        .fetch_all(&state.db)
        .await?
    } else {
        Vec::new()
    };

    // Eager-load the speakers with one query, not one per talk.
    let mut speaker_ids: Vec<i64> = rows.iter().map(|row| row.speaker_id).collect();
    speaker_ids.sort_unstable();
    speaker_ids.dedup();
    let speakers: HashMap<i64, Speaker> = if speaker_ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as::<_, Speaker>("SELECT id, name, bio FROM users WHERE id = ANY($1)")
            .bind(&speaker_ids)
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .map(|speaker| (speaker.id, speaker))
            .collect()
    };

    let items = rows
        .into_iter()
        .map(|row| ProgramTalk {
            speaker: speakers.get(&row.speaker_id).cloned(),
            id: row.id,
            title: row.title,
            summary: row.summary,
            level: row.level,
            format: row.format,
            tags: row.tags.0,
        })
        .collect();

    let host = headers.get(HOST).and_then(|h| h.to_str().ok()).unwrap_or("localhost");
    let path = format!("http://{host}{}", uri.path().trim_end_matches('/'));

    Ok(Json(Page::new(items, total as u64, current, path)))
}

/// The `page` query parameter as Laravel Rust reads it: anything that isn't a whole number of at
/// least 1 is page 1.
fn page_number(query: Option<&str>) -> u64 {
    query
        .into_iter()
        .flat_map(|query| query.split('&'))
        .find_map(|pair| pair.strip_prefix("page="))
        .and_then(|page| page.parse::<u64>().ok())
        .map_or(1, |page| page.clamp(1, MAX_PAGE))
}

/// A length-aware page, serialized in the shape of Laravel's `LengthAwarePaginator`.
#[derive(Serialize)]
pub struct Page<T> {
    current_page: u64,
    data: Vec<T>,
    first_page_url: String,
    from: Option<u64>,
    last_page: u64,
    last_page_url: String,
    links: Vec<Link>,
    next_page_url: Option<String>,
    path: String,
    per_page: u64,
    prev_page_url: Option<String>,
    to: Option<u64>,
    total: u64,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Link {
    Page {
        url: Option<String>,
        label: String,
        page: Option<u64>,
        active: bool,
    },
    Gap {
        url: Option<String>,
        label: &'static str,
        active: bool,
    },
}

impl<T> Page<T> {
    fn new(data: Vec<T>, total: u64, current: u64, path: String) -> Self {
        let last = total.div_ceil(PER_PAGE).max(1);
        let url = |page: u64| format!("{path}?page={page}");
        let prev_page_url = (current > 1).then(|| url(current - 1));
        let next_page_url = (current < last).then(|| url(current + 1));
        let (from, to) = match data.len() as u64 {
            0 => (None, None),
            count => {
                let from = (current - 1) * PER_PAGE + 1;
                (Some(from), Some(from + count - 1))
            }
        };

        let mut links = vec![Link::Page {
            url: prev_page_url.clone(),
            label: "&laquo; Previous".into(),
            page: (current > 1).then(|| current - 1),
            active: false,
        }];
        for (index, run) in windows(current, last).into_iter().enumerate() {
            if index > 0 {
                links.push(Link::Gap {
                    url: None,
                    label: "...",
                    active: false,
                });
            }
            links.extend(run.map(|page| Link::Page {
                url: Some(url(page)),
                label: page.to_string(),
                page: Some(page),
                active: page == current,
            }));
        }
        links.push(Link::Page {
            url: next_page_url.clone(),
            label: "Next &raquo;".into(),
            page: (current < last).then(|| current + 1),
            active: false,
        });

        Self {
            current_page: current,
            data,
            first_page_url: url(1),
            from,
            last_page: last,
            last_page_url: url(last),
            links,
            next_page_url,
            path,
            per_page: PER_PAGE,
            prev_page_url,
            to,
            total,
        }
    }
}

/// The runs of page numbers shown in `links`, with a gap between runs: Laravel Rust's `UrlWindow`.
#[expect(clippy::single_range_in_vec_init, reason = "each range is one run of page links")]
fn windows(current: u64, last: u64) -> Vec<std::ops::RangeInclusive<u64>> {
    let side = ON_EACH_SIDE;
    if last < side * 2 + 8 {
        return vec![1..=last];
    }
    let window = side + 4;
    let (start, finish) = (1..=2, last - 1..=last);

    if current <= window {
        vec![1..=window + side, finish]
    } else if current > last - window {
        vec![start, last + 1 - (window + side)..=last]
    } else {
        vec![start, current - side..=current + side, finish]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_page_like_laravel() {
        assert_eq!(page_number(None), 1);
        assert_eq!(page_number(Some("page=3")), 3);
        assert_eq!(page_number(Some("x=1&page=0")), 1);
        assert_eq!(page_number(Some("page=abc")), 1);
    }

    #[test]
    fn windows_match_laravel_rust() {
        assert_eq!(windows(1, 5), vec![1..=5]);
        assert_eq!(windows(1, 43), vec![1..=10, 42..=43]);
        assert_eq!(windows(20, 43), vec![1..=2, 17..=23, 42..=43]);
        assert_eq!(windows(43, 43), vec![1..=2, 34..=43]);
    }
}
