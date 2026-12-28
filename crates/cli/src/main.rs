mod users;

use clap::{Parser, Subcommand};

use users::UserCommand;

#[derive(Debug, thiserror::Error)]
enum CliError {
    #[error(transparent)]
    Db(#[from] domain::DbError),
    #[error(transparent)]
    Config(#[from] common::ConfigError),
    #[error("user not found: {0}")]
    UserNotFound(String),
    #[error("{0}")]
    Usage(String),
}

type Result<T> = std::result::Result<T, CliError>;

#[derive(Parser)]
#[command(name = "cli", about = "oscillator operations CLI")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run database migrations
    Migrate,
    /// Manage users
    User {
        #[command(subcommand)]
        action: UserCommand,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let database_url = match common::config::database_url() {
        Ok(database_url) => database_url,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let conn = db::connection::get_connection(&database_url).await;

    let result = match cli.command {
        Command::Migrate => match db::run_migrations(&conn).await {
            Ok(()) => {
                println!("migrations applied");
                Ok(())
            }
            Err(err) => Err(CliError::Db(err.into())),
        },
        Command::User { action } => action.run(&conn).await,
    };

    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
