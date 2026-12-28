//! User management commands: create, delete, list, and role changes.

use clap::Subcommand;

use db::Connection;
use domain::{
    auth::service::{AuthService, NewUser},
    refresh_token::repository::RefreshTokenRepo,
    user::{
        models::{UpdateUserModel, UserModel, UserRole},
        repository::UserRepo,
        service::UserService,
    },
};

use crate::{CliError, Result};

#[derive(Subcommand)]
pub enum UserCommand {
    /// Create a user
    Create {
        #[arg(long)]
        username: String,
        #[arg(long)]
        email: String,
        /// Password; prefer --password-stdin to keep it out of shell history
        #[arg(long)]
        password: Option<String>,
        /// Read the password from stdin (one line)
        #[arg(long)]
        password_stdin: bool,
        #[arg(long)]
        display_name: Option<String>,
        #[arg(long, value_enum, default_value = "user")]
        role: RoleArg,
    },
    /// Delete a user by username
    Delete { username: String },
    /// List all users
    List,
    /// Set a user's role
    SetRole {
        username: String,
        #[arg(value_enum)]
        role: RoleArg,
    },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum RoleArg {
    User,
    Editor,
    Admin,
}

impl RoleArg {
    fn to_domain(self) -> UserRole {
        match self {
            RoleArg::User => UserRole::User,
            RoleArg::Editor => UserRole::Editor,
            RoleArg::Admin => UserRole::Admin,
        }
    }
}

impl UserCommand {
    pub async fn run(self, conn: &Connection) -> Result<()> {
        match self {
            UserCommand::Create {
                username,
                email,
                password,
                password_stdin,
                display_name,
                role,
            } => {
                let password = resolve_password(password, password_stdin)?;

                let auth = AuthService::new(UserRepo::new(conn), RefreshTokenRepo::new(conn));
                let user = auth
                    .create_user(NewUser {
                        display_name,
                        username,
                        email,
                        password,
                        role: role.to_domain(),
                    })
                    .await?;
                println!(
                    "created user {} ({}) as {}",
                    user.username,
                    user.id,
                    role_name(user.role)
                );
                Ok(())
            }
            UserCommand::Delete { username } => {
                let repo = UserRepo::new(conn);
                let user = find(&repo, &username).await?;
                repo.delete_one(&user.id).await?;
                println!("deleted user {} ({})", user.username, user.id);
                Ok(())
            }
            UserCommand::List => {
                let service = UserService::new(UserRepo::new(conn));
                let users = service.get_all().await?;
                if users.is_empty() {
                    println!("no users");
                    return Ok(());
                }
                for user in users {
                    println!(
                        "{}\t{}\t{}\t{}",
                        user.username,
                        user.email,
                        role_name(user.role),
                        user.id
                    );
                }
                Ok(())
            }
            UserCommand::SetRole { username, role } => {
                let repo = UserRepo::new(conn);
                let user = find(&repo, &username).await?;
                let previous = role_name(user.role);

                let service = UserService::new(UserRepo::new(conn));
                let updated = service
                    .update_one(
                        &user.id,
                        UpdateUserModel {
                            display_name: user.display_name.clone(),
                            username: user.username.clone(),
                            email: user.email.clone(),
                            role: role.to_domain(),
                        },
                    )
                    .await?;

                match updated {
                    Some(updated) => {
                        println!(
                            "updated {}: role {} -> {}",
                            updated.username,
                            previous,
                            role_name(updated.role)
                        );
                        Ok(())
                    }
                    None => Err(CliError::UserNotFound(username)),
                }
            }
        }
    }
}

async fn find(repo: &UserRepo<'_>, username: &str) -> Result<UserModel> {
    repo.get_by_username(username)
        .await?
        .ok_or_else(|| CliError::UserNotFound(username.to_owned()))
}

/// Resolves the password from `--password` or `--password-stdin`; exactly one
/// must be provided.
fn resolve_password(password: Option<String>, password_stdin: bool) -> Result<String> {
    match (password, password_stdin) {
        (Some(_), true) => Err(CliError::Usage(
            "--password and --password-stdin are mutually exclusive".to_owned(),
        )),
        (None, false) => Err(CliError::Usage(
            "a password is required: pass --password or --password-stdin".to_owned(),
        )),
        (Some(password), false) => Ok(password),
        (None, true) => {
            let mut password = String::new();
            std::io::stdin().read_line(&mut password).map_err(|err| {
                CliError::Usage(format!("failed to read password from stdin: {err}"))
            })?;

            // Strip only the line terminator; any other whitespace is part of
            // the password.
            if password.ends_with('\n') {
                password.pop();
                if password.ends_with('\r') {
                    password.pop();
                }
            }

            if password.is_empty() {
                return Err(CliError::Usage(
                    "password read from stdin is empty".to_owned(),
                ));
            }

            Ok(password)
        }
    }
}

fn role_name(role: UserRole) -> &'static str {
    match role {
        UserRole::User => "user",
        UserRole::Editor => "editor",
        UserRole::Admin => "admin",
    }
}
