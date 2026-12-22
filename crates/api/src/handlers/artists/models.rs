use chrono::{DateTime, Utc};
use domain::artist::models::ArtistModel;
use serde::{Deserialize, Serialize};

pub type ArtistId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: ArtistId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<String>,
    pub name: String,
    pub description: Option<String>,
}

impl From<ArtistModel> for Artist {
    fn from(value: ArtistModel) -> Self {
        Self {
            id: value.id,
            created_at: value.created_at,
            created_by: value.created_by,
            updated_at: value.updated_at,
            updated_by: value.updated_by,
            name: value.name,
            description: value.description,
        }
    }
}
