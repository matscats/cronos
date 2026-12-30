mod error;
mod record;
#[allow(clippy::module_inception)]
mod wal;
mod wal_content;

pub use error::WalError;
pub use wal::Wal;
