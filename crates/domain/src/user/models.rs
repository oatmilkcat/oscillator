use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use std::marker::PhantomData;

pub type UserId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type, Serialize, Deserialize)]
#[sqlx(type_name = "user_role")]
#[sqlx(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Editor,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Users,
    Library,
    Comments,
}

pub trait Action: 'static {
    const KIND: ActionKind;
}

pub trait Resource: 'static {
    const KIND: ResourceKind;
}

pub struct Read;

impl Action for Read {
    const KIND: ActionKind = ActionKind::Read;
}

pub struct Write;

impl Action for Write {
    const KIND: ActionKind = ActionKind::Write;
}

pub struct Users;

impl Resource for Users {
    const KIND: ResourceKind = ResourceKind::Users;
}

pub struct Library;

impl Resource for Library {
    const KIND: ResourceKind = ResourceKind::Library;
}

pub struct Comments;

impl Resource for Comments {
    const KIND: ResourceKind = ResourceKind::Comments;
}

pub struct Permission<A, R> {
    _action: PhantomData<A>,
    _resource: PhantomData<R>,
}

impl<A: Action, R: Resource> Permission<A, R> {
    pub const fn new() -> Self {
        Self {
            _action: PhantomData,
            _resource: PhantomData,
        }
    }

    pub const fn can(role: UserRole) -> bool {
        role.can(A::KIND, R::KIND)
    }
}

impl<A: Action, R: Resource> Default for Permission<A, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl UserRole {
    pub const fn can(&self, action: ActionKind, resource: ResourceKind) -> bool {
        match (self, action) {
            (UserRole::Admin, _) => true,
            (UserRole::Editor, ActionKind::Read) => true,
            (UserRole::Editor, ActionKind::Write) => {
                matches!(resource, ResourceKind::Library | ResourceKind::Comments)
            }
            (UserRole::User, ActionKind::Read) => true,
            (UserRole::User, ActionKind::Write) => matches!(resource, ResourceKind::Comments),
        }
    }
}

#[derive(Debug, FromRow)]
pub struct UserModel {
    pub id: UserId,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub display_name: Option<String>,
    pub username: String,
    pub email: String,
    pub password_hash: Option<String>,
    pub password_reset_token: Option<String>,
    pub role: UserRole,
}

#[derive(Debug)]
pub struct InsertUserModel {
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub display_name: Option<String>,
    pub username: String,
    pub email: String,
    pub password_hash: Option<String>,
    pub role: UserRole,
}

#[derive(Debug)]
pub struct UpdateUserModel {
    pub display_name: Option<String>,
    pub username: String,
    pub email: String,
    pub role: UserRole,
}
