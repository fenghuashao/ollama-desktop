use semver::Version;

use crate::types::CompatibilityLevel;

/// Minimum Ollama version this app can talk to.
pub const MIN_VERSION: &str = "0.1.0";
/// Versions below this are considered outdated.
pub const OUTDATED_BELOW: &str = "0.1.20";

/// Feature name -> minimum Ollama version (ported from the Electron app).
pub const FEATURES: &[(&str, &str)] = &[
    ("streaming", "0.1.5"),
    ("json_mode", "0.1.20"),
    ("function_calling", "0.2.0"),
    ("create_model", "0.0.0"),
    ("pull_model", "0.0.0"),
    ("delete_model", "0.0.0"),
];

fn parse(version: &str) -> Option<Version> {
    Version::parse(version.trim().trim_start_matches('v')).ok()
}

pub fn check(version: &str) -> CompatibilityLevel {
    let Some(v) = parse(version) else {
        // Non-semver versions (dev builds) are treated the same way the JS app did.
        return CompatibilityLevel::Outdated;
    };
    let min = Version::new(0, 1, 0);
    let outdated = Version::new(0, 1, 20);
    if v < min {
        CompatibilityLevel::Incompatible
    } else if v < outdated {
        CompatibilityLevel::Outdated
    } else {
        CompatibilityLevel::Compatible
    }
}

pub fn supported_features(version: &str) -> Vec<String> {
    let Some(v) = parse(version) else {
        return Vec::new();
    };
    FEATURES
        .iter()
        .filter(|(_, min)| parse(min).map(|m| v >= m).unwrap_or(false))
        .map(|(name, _)| name.to_string())
        .collect()
}
