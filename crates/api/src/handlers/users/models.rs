use chrono::{DateTime, Utc};
use domain::user::models::{UserModel, UserRole};
use serde::{Deserialize, Serialize};

pub type UserId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: UserId,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub display_name: Option<String>,
    pub username: String,
    pub email: String,
    pub role: UserRole,
}

impl From<UserModel> for User {
    fn from(value: UserModel) -> Self {
        Self {
            id: value.id,
            created_at: value.created_at,
            updated_at: value.updated_at,
            display_name: value.display_name,
            username: value.username,
            email: value.email,
            role: value.role,
        }
    }
}
