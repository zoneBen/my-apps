//! Scopes available to Open API keys (see docs/09-open-api-ai.md).

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

macro_rules! scopes {
    ($($variant:ident => $value:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Scope {
            $(#[serde(rename = $value)] $variant),+
        }

        impl Scope {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value),+
                }
            }

            pub fn parse(value: &str) -> Result<Self, CoreError> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    other => Err(CoreError::UnknownScope(other.to_owned())),
                }
            }
        }
    };
}

scopes! {
    ProductsRead => "products:read",
    ProductsWrite => "products:write",
    ProductsPublish => "products:publish",
    ChannelsWrite => "channels:write",
    UploadsWrite => "uploads:write",
    ReleasesRead => "releases:read",
    ReleasesWrite => "releases:write",
    ReleasesPublish => "releases:publish",
    AdsWrite => "ads:write",
    NoticesWrite => "notices:write",
    MetricsRead => "metrics:read",
}

impl Scope {
    /// Recommended default preset: upload drafts only, no publishing.
    pub fn ai_draft_preset() -> Vec<Self> {
        vec![
            Self::ProductsRead,
            Self::ProductsWrite,
            Self::ChannelsWrite,
            Self::UploadsWrite,
            Self::ReleasesRead,
            Self::ReleasesWrite,
        ]
    }

    /// Upload, release publishing and product shelf publishing preset.
    pub fn ai_publish_preset() -> Vec<Self> {
        let mut scopes = Self::ai_draft_preset();
        scopes.push(Self::ReleasesPublish);
        scopes.push(Self::ProductsPublish);
        scopes
    }

    /// Read-only monitoring preset.
    pub fn readonly_preset() -> Vec<Self> {
        vec![Self::ProductsRead, Self::ReleasesRead, Self::MetricsRead]
    }
}

pub fn parse_scopes(values: &[String]) -> Result<Vec<Scope>, CoreError> {
    values.iter().map(|value| Scope::parse(value)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_scopes_and_rejects_unknown() {
        for scope in Scope::ALL {
            assert_eq!(Scope::parse(scope.as_str()).unwrap(), *scope);
        }
        assert!(Scope::parse("admin:all").is_err());
    }

    #[test]
    fn presets_match_documented_permissions() {
        let draft = Scope::ai_draft_preset();
        assert!(draft.contains(&Scope::UploadsWrite));
        assert!(!draft.contains(&Scope::ReleasesPublish));
        assert!(!draft.contains(&Scope::ProductsPublish));

        let publish = Scope::ai_publish_preset();
        assert!(publish.contains(&Scope::ReleasesPublish));
        assert!(publish.contains(&Scope::ProductsPublish));
        assert_eq!(publish.len(), draft.len() + 2);
    }
}
