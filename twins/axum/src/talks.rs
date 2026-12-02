use std::collections::HashSet;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::NaiveDateTime;
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::types::Json as JsonColumn;

use crate::AppState;
use crate::auth::AuthUser;
use crate::error::{AppError, ValidationErrors};
use crate::time::serialize_opt;

const LEVELS: [&str; 3] = ["beginner", "intermediate", "advanced"];
const FORMATS: [&str; 3] = ["talk", "workshop", "lightning"];

#[derive(Serialize, sqlx::FromRow)]
pub struct Talk {
    id: i64,
    conference_id: i64,
    speaker_id: i64,
    title: String,
    summary: String,
    level: String,
    format: String,
    status: String,
    tags: JsonColumn<Vec<String>>,
    #[serde(serialize_with = "serialize_opt")]
    submitted_at: Option<NaiveDateTime>,
    #[serde(serialize_with = "serialize_opt")]
    decided_at: Option<NaiveDateTime>,
    #[serde(serialize_with = "serialize_opt")]
    created_at: Option<NaiveDateTime>,
    #[serde(serialize_with = "serialize_opt")]
    updated_at: Option<NaiveDateTime>,
}

struct NewTalk {
    title: String,
    summary: String,
    level: String,
    format: String,
    tags: Vec<String>,
}

/// `POST /api/v1/conferences/{slug}/talks`: a signed-in speaker drafts a talk while the CFP is open.
pub async fn store(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    body: Bytes,
) -> Result<(StatusCode, Json<Talk>), AppError> {
    let (conference_id, cfp_closed): (i64, bool) =
        sqlx::query_as("SELECT id, cfp_closes_at <= (now() AT TIME ZONE 'UTC') FROM conferences WHERE slug = $1")
            .bind(&slug)
            .fetch_optional(&state.db)
            .await?
            .ok_or(AppError::NotFound)?;
    if cfp_closed {
        return Err(AppError::Forbidden("The call for papers is closed."));
    }

    let body: Value = serde_json::from_slice(&body).map_err(|error| AppError::BadJson(error.to_string()))?;
    let input = validate(body.as_object()).map_err(AppError::Invalid)?;

    let talk = sqlx::query_as::<_, Talk>(
        "INSERT INTO talks
            (conference_id, speaker_id, title, summary, level, format, status, tags, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, 'draft', $7, now() AT TIME ZONE 'UTC', now() AT TIME ZONE 'UTC')
         RETURNING id, conference_id, speaker_id, title, summary, level, format, status, tags,
                   submitted_at, decided_at, created_at, updated_at",
    )
    .bind(conference_id)
    .bind(user.id)
    .bind(input.title)
    .bind(input.summary)
    .bind(input.level)
    .bind(input.format)
    .bind(JsonColumn(input.tags))
    .fetch_one(&state.db)
    .await?;

    Ok((StatusCode::CREATED, Json(talk)))
}

/// The rules of Podium's `NewTalk`, with its messages and in the order it reports them.
fn validate(body: Option<&Map<String, Value>>) -> Result<NewTalk, ValidationErrors> {
    let empty = Map::new();
    let body = body.unwrap_or(&empty);
    let mut errors = ValidationErrors::default();

    let title = string(body, "title", 255, &mut errors);
    let summary = string(body, "summary", 5000, &mut errors);
    let tags = tags(body, &mut errors);
    let level = one_of(body, "level", &LEVELS, &mut errors);
    let format = one_of(body, "format", &FORMATS, &mut errors);

    match (title, summary, tags, level, format) {
        (Some(title), Some(summary), Some(tags), Some(level), Some(format)) if errors.is_empty() => Ok(NewTalk {
            title,
            summary,
            level,
            format,
            tags,
        }),
        _ => Err(errors),
    }
}

fn is_blank(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(items)) => items.is_empty(),
        _ => false,
    }
}

/// A required string of at most `max` characters.
fn string(body: &Map<String, Value>, field: &str, max: usize, errors: &mut ValidationErrors) -> Option<String> {
    let value = body.get(field);
    if is_blank(value) {
        errors.add(field, format!("The {field} field is required."));
        return None;
    }
    let Some(Value::String(text)) = value else {
        errors.add(field, format!("The {field} field must be a string."));
        return None;
    };
    if text.chars().count() > max {
        errors.add(
            field,
            format!("The {field} field must not be greater than {max} characters."),
        );
        return None;
    }
    Some(text.clone())
}

/// A required string from a fixed set, like a Rust enum field.
fn one_of(body: &Map<String, Value>, field: &str, allowed: &[&str], errors: &mut ValidationErrors) -> Option<String> {
    let value = body.get(field);
    if is_blank(value) {
        errors.add(field, format!("The {field} field is required."));
        return None;
    }
    match value {
        Some(Value::String(text)) if allowed.contains(&text.as_str()) => Some(text.clone()),
        Some(Value::String(_)) => {
            errors.add(field, format!("The selected {field} is invalid."));
            None
        }
        _ => {
            errors.add(field, format!("The {field} field is invalid."));
            None
        }
    }
}

/// Optional, at most 5 distinct tags, each a non-empty string of at most 30 characters.
fn tags(body: &Map<String, Value>, errors: &mut ValidationErrors) -> Option<Vec<String>> {
    let items = match body.get("tags") {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            errors.add("tags", "The tags field must be an array.".into());
            return None;
        }
    };

    let mut valid = true;
    if items.len() > 5 {
        errors.add("tags", "The tags field must not have more than 5 items.".into());
        valid = false;
    }
    let mut seen = HashSet::new();
    if !items.iter().all(|item| seen.insert(item)) {
        errors.add("tags", "The tags field has a duplicate value.".into());
        valid = false;
    }

    let mut tags = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let field = format!("tags.{index}");
        match item {
            _ if is_blank(Some(item)) => errors.add(&*field, format!("The {field} field is required.")),
            Value::String(tag) if tag.chars().count() > 30 => errors.add(
                &*field,
                format!("The {field} field must not be greater than 30 characters."),
            ),
            Value::String(tag) => {
                tags.push(tag.clone());
                continue;
            }
            _ => errors.add(&*field, format!("The {field} field must be a string.")),
        }
        valid = false;
    }

    valid.then_some(tags)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn errors_of(body: Value) -> Value {
        match validate(body.as_object()) {
            Ok(_) => Value::Null,
            Err(errors) => serde_json::to_value(errors).unwrap(),
        }
    }

    #[test]
    fn accepts_a_valid_talk() {
        let body = json!({"title": "t", "summary": "s", "level": "beginner", "format": "talk", "tags": ["a", "b"]});
        let talk = validate(body.as_object()).ok().unwrap();
        assert_eq!(talk.tags, ["a", "b"]);
    }

    #[test]
    fn reports_like_podium() {
        let body = json!({
            "title": "x".repeat(300), "summary": "", "level": "expert", "format": 3,
            "tags": ["a", "a", "", "y".repeat(40), "b", "c"],
        });
        assert_eq!(
            errors_of(body),
            json!({
                "title": ["The title field must not be greater than 255 characters."],
                "summary": ["The summary field is required."],
                "tags": ["The tags field must not have more than 5 items.", "The tags field has a duplicate value."],
                "tags.2": ["The tags.2 field is required."],
                "tags.3": ["The tags.3 field must not be greater than 30 characters."],
                "level": ["The selected level is invalid."],
                "format": ["The format field is invalid."],
            })
        );
    }
}
