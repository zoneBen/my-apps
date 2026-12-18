pub mod admin;
pub mod client;
pub mod health;
pub mod open;
pub mod public;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    health::router()
        .merge(public::router())
        .merge(admin::router())
        .merge(client::router())
        .merge(open::router())
}
