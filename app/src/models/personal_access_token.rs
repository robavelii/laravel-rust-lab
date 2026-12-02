use laravel::model::{BelongsTo, model};
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct PersonalAccessToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PersonalAccessToken {
    /// Issues a token and returns it with the plain-text secret, which is never stored.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<(Self, String)> {
        let plain = str::random(48);

        let token = laravel::model::create!(PersonalAccessToken {
            user,
            name,
            token_hash: Self::hash(&plain),
        })
        .await?;

        Ok((token, plain))
    }

    pub fn hash(plain: &str) -> String {
        hex::encode(Sha256::digest(plain.as_bytes()))
    }
}
