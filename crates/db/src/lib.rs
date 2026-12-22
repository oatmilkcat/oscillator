use std::ops::Deref;

pub mod connection;
pub use connection::Connection;

pub async fn run_migrations(conn: &Connection) -> Result<(), sqlx::Error> {
    sqlx::migrate!().run(conn.deref()).await?;

    Ok(())
}
