//! Core domain enums shared by API, storage and database layers.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident { $($variant:ident => $value:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $value)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value),+
                }
            }

            pub fn parse(value: &str) -> Result<Self, CoreError> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    other => Err(CoreError::InvalidEnumValue(other.to_owned())),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = CoreError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s)
            }
        }
    };
}

string_enum! {
    /// Type of managed software asset.
    pub enum ProductType {
        Firmware => "firmware",
        Image => "image",
        App => "app",
        Pc => "pc",
        Cli => "cli",
    }
}

string_enum! {
    /// Publication lifecycle of a product.
    pub enum ProductStatus {
        Draft => "draft",
        Published => "published",
        Archived => "archived",
    }
}

string_enum! {
    /// Lifecycle of a release under a channel.
    pub enum ReleaseStatus {
        Draft => "draft",
        Published => "published",
        Yanked => "yanked",
    }
}

string_enum! {
    /// Kind of artifact attached to a release.
    pub enum ArtifactKind {
        Installer => "installer",
        Firmware => "firmware",
        Image => "image",
        Archive => "archive",
        Checksum => "checksum",
        Signature => "signature",
        Other => "other",
    }
}

string_enum! {
    /// Severity of a security notice.
    pub enum NoticeSeverity {
        Info => "info",
        Warning => "warning",
        Critical => "critical",
    }
}

string_enum! {
    /// Who performed an audited action.
    pub enum ActorType {
        Admin => "admin",
        ApiKey => "api_key",
        System => "system",
    }
}

string_enum! {
    /// Splash ad media type.
    pub enum MediaType {
        Image => "image",
        Video => "video",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_round_trip() {
        for ty in ProductType::ALL {
            assert_eq!(ProductType::parse(ty.as_str()).unwrap(), *ty);
        }
        for status in ProductStatus::ALL {
            assert_eq!(status.as_str().parse::<ProductStatus>().unwrap(), *status);
        }
        assert!(ProductType::parse("unknown").is_err());
    }

    #[test]
    fn serde_uses_snake_case_values() {
        let json = serde_json::to_string(&ProductType::Firmware).unwrap();
        assert_eq!(json, "\"firmware\"");
        assert_eq!(ActorType::ApiKey.as_str(), "api_key");
    }
}
