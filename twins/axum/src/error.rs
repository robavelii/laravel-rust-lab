use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::json;

/// Every failure a handler can return, rendered the way Podium renders it.
pub enum AppError {
    NotFound,
    Unauthenticated,
    Forbidden(&'static str),
    BadJson(String),
    Invalid(ValidationErrors),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, json!({ "message": "Not Found" })),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, json!({ "message": "Unauthenticated." })),
            Self::Forbidden(message) => (StatusCode::FORBIDDEN, json!({ "message": message })),
            Self::BadJson(reason) => (
                StatusCode::BAD_REQUEST,
                json!({ "message": format!("Invalid JSON body: {reason}") }),
            ),
            Self::Invalid(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "message": errors.summary(), "errors": errors }),
            ),
            Self::Database(error) => {
                eprintln!("database error: {error}");
                (StatusCode::INTERNAL_SERVER_ERROR, json!({ "message": "Server Error" }))
            }
        };

        (status, Json(body)).into_response()
    }
}

/// Validation messages per field, kept in the order the rules ran.
#[derive(Default)]
pub struct ValidationErrors(Vec<(String, Vec<String>)>);

impl ValidationErrors {
    pub fn add(&mut self, field: impl Into<String>, message: String) {
        let field = field.into();
        match self.0.iter_mut().find(|(name, _)| *name == field) {
            Some((_, messages)) => messages.push(message),
            None => self.0.push((field, vec![message])),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// "The title field is required. (and 2 more errors)", as Laravel words it.
    fn summary(&self) -> String {
        let mut messages = self.0.iter().flat_map(|(_, messages)| messages);
        let first = messages
            .next()
            .cloned()
            .unwrap_or_else(|| "The given data was invalid.".into());
        match messages.count() {
            0 => first,
            1 => format!("{first} (and 1 more error)"),
            more => format!("{first} (and {more} more errors)"),
        }
    }
}

impl Serialize for ValidationErrors {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (field, messages) in &self.0 {
            map.serialize_entry(field, messages)?;
        }
        map.end()
    }
}
