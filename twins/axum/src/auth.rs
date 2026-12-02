use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::{Json, extract::FromRef};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::error::AppError;

/// The user behind a `Authorization: Bearer <token>` header. Tokens are stored as the hex
/// SHA-256 of the plain token, as Podium stores them.
#[derive(Serialize, sqlx::FromRow)]
pub struct AuthUser {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
    pub bio: Option<String>,
}

impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or(AppError::Unauthenticated)?;
        let hash = hex::encode(Sha256::digest(token.as_bytes()));

        let state = AppState::from_ref(state);
        sqlx::query_as::<_, AuthUser>(
            "SELECT u.id, u.name, u.email, u.role, u.bio
             FROM personal_access_tokens t
             JOIN users u ON u.id = t.user_id
             WHERE t.token_hash = $1",
        )
        .bind(hash)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthenticated)
    }
}

/// `GET /api/v1/me`: the signed-in user's own profile.
pub async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}
