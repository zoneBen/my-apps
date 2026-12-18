use apphub_db::Database;
use apphub_storage::LocalStorage;

/// Shared application state for all route handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub storage: LocalStorage,
    pub version: &'static str,
    pub max_body_bytes: usize,
}
