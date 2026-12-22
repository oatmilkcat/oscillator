use crate::{
    DbResult,
    user::{
        models::{UpdateUserModel, UserId, UserModel},
        repository::UserRepo,
    },
};

#[derive(Debug, Clone)]
pub struct UserService<'a> {
    repo: UserRepo<'a>,
}

impl<'a> UserService<'a> {
    pub fn new(repo: UserRepo<'a>) -> Self {
        Self { repo }
    }

    pub async fn get_all(&self) -> DbResult<Vec<UserModel>> {
        self.repo.get_all().await
    }

    pub async fn get_by_id(&self, id: &UserId) -> DbResult<Option<UserModel>> {
        self.repo.get_by_id(id).await
    }

    pub async fn update_one(
        &self,
        id: &UserId,
        update: UpdateUserModel,
    ) -> DbResult<Option<UserModel>> {
        self.repo.update_one(id, update).await
    }

    pub async fn delete_one(&self, id: &UserId) -> DbResult<u64> {
        self.repo.delete_one(id).await
    }
}
