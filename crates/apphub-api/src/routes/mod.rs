pub mod admin;
pub mod client;
pub mod health;
pub mod open;
pub mod public;

use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    health::router()
        .merge(public::router())
        .merge(admin::router(state.clone()))
        .merge(client::router(state.clone()))
        .merge(open::router(state))
}
