use async_trait::async_trait;
use tokio::io::AsyncRead;

#[async_trait]
pub trait TrackSource: Send + Sync {
    async fn open(&self) -> Result<Box<dyn AsyncRead>, std::io::Error>;
    async fn size(&self) -> Result<u64, std::io::Error>;
}
