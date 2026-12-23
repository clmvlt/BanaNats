//! Recherche d'une version plus récente parmi les releases GitHub.

use std::time::Duration;

use semver::Version;
use serde::Serialize;

const LATEST_RELEASE: &str = "https://api.github.com/repos/clmvlt/BanaNats/releases/latest";

#[derive(Debug, PartialEq, Serialize)]
pub struct About {
    pub current_version: String,
    pub latest_version: String,
    pub should_update: bool,
}

pub async fn check(current: &str) -> anyhow::Result<About> {
    let client = reqwest::Client::builder().user_agent("bananats").timeout(Duration::from_secs(5)).build()?;
    let response = client.get(LATEST_RELEASE).send().await?;
    // tant qu'aucune version n'est publiée, GitHub répond 404
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(compare(current, current));
    }
    let release: serde_json::Value = response.error_for_status()?.json().await?;
    Ok(compare(current, release["tag_name"].as_str().unwrap_or(current)))
}

fn compare(current: &str, latest: &str) -> About {
    let parse = |version: &str| Version::parse(version.trim_start_matches('v')).ok();
    // une version illisible (build local) ne réclame jamais de mise à jour
    let should_update = matches!((parse(current), parse(latest)), (Some(c), Some(l)) if l > c);
    About { current_version: current.into(), latest_version: latest.into(), should_update }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_version_is_proposed() {
        assert!(compare("v1.2.0", "v1.10.0").should_update);
        assert!(compare("1.2.0-rc.1", "v1.2.0").should_update);
        assert!(!compare("v1.2.0", "v1.2.0").should_update);
        assert!(!compare("v2.0.0", "v1.9.9").should_update);
        assert!(!compare("dev", "v1.0.0").should_update);
    }
}
