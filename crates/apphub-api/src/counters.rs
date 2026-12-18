//! In-memory view counting with per-visitor daily dedupe and periodic flush.

use std::collections::HashMap;

use apphub_db::{now_ms, repo};

use crate::state::AppState;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Default)]
pub struct ViewTracker {
    pending: HashMap<String, i64>,
    seen: HashMap<String, i64>,
}

/// Register a product view. Returns `true` when this visitor counted today
/// (pending a flush to the database), `false` for duplicates.
pub fn register_view(state: &AppState, product_id: &str, visitor_id: &str, now: i64) -> bool {
    let day = now.div_euclid(DAY_MS);
    let key = format!("{product_id}:{visitor_id}:{day}");
    let mut tracker = state
        .view_tracker
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if tracker.seen.contains_key(&key) {
        return false;
    }
    tracker.seen.insert(key, day);
    *tracker.pending.entry(product_id.to_owned()).or_insert(0) += 1;
    if tracker.seen.len() > 20_000 {
        let cutoff = day - 1;
        tracker.seen.retain(|_, seen_day| *seen_day >= cutoff);
    }
    true
}

/// Flush buffered view counts to products and hourly metrics.
/// Failed batches are re-queued for a later attempt.
pub async fn flush_views(state: &AppState) {
    let pending: Vec<(String, i64)> = {
        let mut tracker = state
            .view_tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut tracker.pending).into_iter().collect()
    };
    if pending.is_empty() {
        return;
    }

    let now = now_ms();
    let db = state.db.clone();
    for (product_id, delta) in pending {
        let result = async {
            let mut tx = db.begin().await?;
            repo::products::increment_views(&mut tx, &product_id, delta, now).await?;
            tx.commit().await
        }
        .await;

        if let Err(err) = result {
            tracing::error!(
                error = %err,
                product_id = %product_id,
                delta,
                "failed to flush view counts; requeuing"
            );
            let mut tracker = state
                .view_tracker
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *tracker.pending.entry(product_id).or_insert(0) += delta;
        }
    }
}
