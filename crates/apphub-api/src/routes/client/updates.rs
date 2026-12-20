use std::hash::Hasher;

use apphub_core::Version;
use apphub_db::models::Release;
use apphub_db::{repo, DbAccess};
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use twox_hash::XxHash32;

use super::guard::{normalize_token, optional_device_id, ClientContext};
use super::public_file_url;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct UpdateCheckBody {
    pub current_version: String,
    pub channel: Option<String>,
    pub platform: String,
    pub arch: String,
}

#[derive(Debug, Serialize)]
pub struct ClientArtifactDto {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub download_url: String,
}

#[derive(Debug, Serialize)]
pub struct UpdateReleaseDto {
    pub id: String,
    pub version: String,
    pub title: String,
    pub notes_md: String,
    pub published_at: Option<i64>,
    pub min_supported_version: Option<String>,
    pub artifacts: Vec<ClientArtifactDto>,
}

#[derive(Debug, Serialize)]
pub struct UpdateCheckData {
    pub current_version: String,
    pub channel: String,
    pub update_available: bool,
    pub mandatory: bool,
    pub reason: Option<String>,
    pub latest_version: Option<String>,
    pub release: Option<UpdateReleaseDto>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/client/updates/check", post(check_update))
}

/// Deterministic rollout bucket in `0..100` for a device and release version.
pub(crate) fn rollout_bucket(product_id: &str, device_id: &str, version: &str) -> u32 {
    let mut hasher = XxHash32::with_seed(0);
    hasher.write(format!("{product_id}:{device_id}:{version}").as_bytes());
    (hasher.finish() % 100) as u32
}

fn is_rollout_eligible(release: &Release, product_id: &str, device_id: Option<&str>) -> bool {
    if release.mandatory {
        return true;
    }
    if release.rollout_percent >= 100 {
        return true;
    }
    if release.rollout_percent <= 0 {
        return false;
    }
    match device_id {
        Some(device_id) => {
            rollout_bucket(product_id, device_id, &release.version) < release.rollout_percent as u32
        }
        None => false,
    }
}

/// Pure upgrade selection algorithm (see docs/05-client-protocol.md).
/// `candidates` must contain published releases sorted by SemVer descending.
pub(crate) fn choose_update<'a>(
    candidates: &'a [(Release, Version)],
    product_id: &str,
    current: Option<&Version>,
    device_id: Option<&str>,
) -> Option<(&'a Release, bool, &'static str)> {
    let latest = candidates.first()?;

    if let Some(current) = current {
        if let Some(min_supported) = latest
            .0
            .min_supported_version
            .as_deref()
            .and_then(|value| Version::parse(value).ok())
        {
            if current < &min_supported {
                return Some((&latest.0, true, "below_min_supported"));
            }
        }

        for (release, version) in candidates {
            if version <= current {
                continue;
            }
            if release.mandatory {
                return Some((release, true, "mandatory_release"));
            }
            if is_rollout_eligible(release, product_id, device_id) {
                return Some((release, false, "newer_version"));
            }
        }
        None
    } else {
        for (release, _version) in candidates {
            if release.mandatory || is_rollout_eligible(release, product_id, device_id) {
                return Some((release, release.mandatory, "newer_version"));
            }
        }
        None
    }
}

async fn resolve_channel_strict<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    slug: Option<&str>,
) -> ApiResult<(String, String)> {
    let channels = repo::channels::list_channels(exec, product_id)
        .await
        .map_err(ApiError::from_db)?;
    if let Some(slug) = slug.map(str::trim).filter(|value| !value.is_empty()) {
        return channels
            .into_iter()
            .find(|channel| channel.slug.eq_ignore_ascii_case(slug))
            .map(|channel| (channel.id, channel.slug))
            .ok_or_else(|| {
                ApiError::validation_details("通道不存在", json!({ "field": "channel" }))
            });
    }
    let chosen = channels
        .iter()
        .find(|channel| channel.is_default)
        .or_else(|| channels.first())
        .cloned()
        .ok_or_else(|| ApiError::validation("产品尚未配置升级通道"))?;
    Ok((chosen.id, chosen.slug))
}

async fn check_update(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<UpdateCheckBody>,
) -> ApiResult<Json<ApiResponse<UpdateCheckData>>> {
    let platform = normalize_token(&body.platform, "platform", 32)?;
    let arch = normalize_token(&body.arch, "arch", 32)?;

    let raw_current = body.current_version.trim().to_owned();
    let (current_version, current_echo) = if raw_current.is_empty() {
        (None, "0.0.0".to_owned())
    } else {
        let parsed = Version::parse(&raw_current).map_err(|_| {
            ApiError::validation_details(
                "current_version 必须是合法的 SemVer 版本号",
                json!({ "field": "current_version" }),
            )
        })?;
        (Some(parsed), raw_current)
    };

    let mut db = state.db.clone();
    let (channel_id, channel_slug) =
        resolve_channel_strict(&mut db, &context.product_id, body.channel.as_deref()).await?;

    let releases = repo::releases::list_published_for_target(
        &mut db,
        &context.product_id,
        &channel_id,
        &platform,
        &arch,
    )
    .await
    .map_err(ApiError::from_db)?;
    let mut candidates: Vec<(Release, Version)> = releases
        .into_iter()
        .filter_map(|release| {
            Version::parse(&release.version)
                .ok()
                .map(|version| (release, version))
        })
        .collect();
    candidates.sort_by(|left, right| right.1.cmp(&left.1));

    let device_id = optional_device_id(&headers);
    let selected = choose_update(
        &candidates,
        &context.product_id,
        current_version.as_ref(),
        device_id.as_deref(),
    );

    let Some((release, mandatory, reason)) = selected else {
        return Ok(ok(
            UpdateCheckData {
                current_version: current_echo,
                channel: channel_slug,
                update_available: false,
                mandatory: false,
                reason: None,
                latest_version: None,
                release: None,
            },
            Some(request_id.0),
        ));
    };

    let artifacts = repo::releases::list_artifacts(&mut db, &release.id)
        .await
        .map_err(ApiError::from_db)?;
    let artifacts = artifacts
        .into_iter()
        .map(|artifact| {
            let download_url = match artifact.external_url.as_deref() {
                Some(url) => url.to_owned(),
                None => format!(
                    "{}?download=1",
                    public_file_url(&state, artifact.file_id.as_deref().unwrap_or_default())
                ),
            };
            ClientArtifactDto {
                download_url,
                id: artifact.id,
                name: artifact.name,
                kind: artifact.kind,
                size_bytes: artifact.size_bytes,
                sha256: artifact.sha256,
                signature: artifact.signature,
            }
        })
        .collect();

    let release_dto = UpdateReleaseDto {
        id: release.id.clone(),
        version: release.version.clone(),
        title: release.title.clone(),
        notes_md: release.notes_md.clone(),
        published_at: release.published_at,
        min_supported_version: release.min_supported_version.clone(),
        artifacts,
    };

    Ok(ok(
        UpdateCheckData {
            current_version: current_echo,
            channel: channel_slug,
            update_available: true,
            mandatory,
            reason: Some(reason.to_owned()),
            latest_version: Some(release.version.clone()),
            release: Some(release_dto),
        },
        Some(request_id.0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(value: &str) -> Version {
        Version::parse(value).expect("valid version")
    }

    fn release(
        version_str: &str,
        mandatory: bool,
        rollout_percent: i64,
        min_supported: Option<&str>,
    ) -> (Release, Version) {
        (
            Release {
                id: format!("rel-{version_str}"),
                product_id: "prod-1".to_owned(),
                channel_id: "chan-1".to_owned(),
                version: version_str.to_owned(),
                platform: "firmware".to_owned(),
                arch: "arm64".to_owned(),
                title: String::new(),
                notes_md: String::new(),
                status: "published".to_owned(),
                mandatory,
                min_supported_version: min_supported.map(str::to_owned),
                rollout_percent,
                published_at: Some(1),
                created_at: 1,
                updated_at: 1,
            },
            version(version_str),
        )
    }

    fn candidates(list: Vec<(&str, bool, i64, Option<&str>)>) -> Vec<(Release, Version)> {
        let mut items: Vec<_> = list
            .into_iter()
            .map(|(v, mandatory, rollout, min)| release(v, mandatory, rollout, min))
            .collect();
        items.sort_by(|a, b| b.1.cmp(&a.1));
        items
    }

    #[test]
    fn selects_higher_version_or_none_when_current() {
        let items = candidates(vec![
            ("1.2.0", false, 100, None),
            ("1.3.0", false, 100, None),
        ]);
        let selected =
            choose_update(&items, "prod-1", Some(&version("1.2.0")), None).expect("update");
        assert_eq!(selected.0.version, "1.3.0");
        assert!(!selected.1);
        assert_eq!(selected.2, "newer_version");

        let current = version("1.3.0");
        assert!(choose_update(&items, "prod-1", Some(&current), None).is_none());
        assert!(choose_update(&[], "prod-1", Some(&current), None).is_none());
    }

    #[test]
    fn mandatory_flag_forces_update() {
        let items = candidates(vec![("1.3.0", true, 0, None), ("1.2.0", false, 100, None)]);
        let selected =
            choose_update(&items, "prod-1", Some(&version("1.2.0")), None).expect("update");
        assert_eq!(selected.0.version, "1.3.0");
        assert!(selected.1);
        assert_eq!(selected.2, "mandatory_release");
    }

    #[test]
    fn below_min_supported_forces_latest_and_bypasses_rollout() {
        let items = candidates(vec![
            ("2.0.0", false, 0, Some("1.5.0")),
            ("1.6.0", false, 100, None),
        ]);
        let selected =
            choose_update(&items, "prod-1", Some(&version("1.0.0")), None).expect("update");
        assert_eq!(selected.0.version, "2.0.0");
        assert!(selected.1);
        assert_eq!(selected.2, "below_min_supported");

        // At exactly min_supported_version, normal selection applies: the 0%
        // rollout on 2.0.0 is skipped and the lower fully rolled out release wins.
        let selected =
            choose_update(&items, "prod-1", Some(&version("1.5.0")), None).expect("update");
        assert_eq!(selected.0.version, "1.6.0");
        assert!(!selected.1);
        assert_eq!(selected.2, "newer_version");

        let selected = choose_update(&items, "prod-1", Some(&version("2.0.0")), None);
        assert!(selected.is_none());
    }

    #[test]
    fn rollout_skips_ineligible_devices_and_falls_back() {
        // Highest release is 0% rollout, lower release is fully rolled out.
        let items = candidates(vec![("2.0.0", false, 0, None), ("1.5.0", false, 100, None)]);
        let selected = choose_update(&items, "prod-1", Some(&version("1.0.0")), Some("device-1"))
            .expect("update");
        assert_eq!(selected.0.version, "1.5.0");
        assert_eq!(selected.2, "newer_version");

        // Without a device id only fully rolled out releases are eligible.
        let partial = candidates(vec![("2.0.0", false, 50, None)]);
        assert!(choose_update(&partial, "prod-1", Some(&version("1.0.0")), None).is_none());
    }

    #[test]
    fn rollout_bucket_is_deterministic_and_percentage_applies() {
        let bucket = rollout_bucket("prod-1", "device-1", "2.0.0");
        assert_eq!(bucket, rollout_bucket("prod-1", "device-1", "2.0.0"));
        assert!(bucket < 100);

        let eligible = candidates(vec![("2.0.0", false, bucket as i64 + 1, None)]);
        let selected = choose_update(
            &eligible,
            "prod-1",
            Some(&version("1.0.0")),
            Some("device-1"),
        )
        .expect("eligible");
        assert_eq!(selected.0.version, "2.0.0");

        // A rollout percentage equal to the device bucket does not include it.
        let skipped = candidates(vec![("2.0.0", false, bucket as i64, None)]);
        assert!(choose_update(
            &skipped,
            "prod-1",
            Some(&version("1.0.0")),
            Some("device-1")
        )
        .is_none());
    }

    #[test]
    fn empty_current_version_selects_latest_eligible() {
        let items = candidates(vec![
            ("2.0.0", false, 100, None),
            ("1.5.0", false, 100, None),
        ]);
        let selected = choose_update(&items, "prod-1", None, Some("device-1")).expect("update");
        assert_eq!(selected.0.version, "2.0.0");
        assert!(!selected.1);
        assert_eq!(selected.2, "newer_version");
    }
}
