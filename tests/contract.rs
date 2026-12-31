//! Checks the paths this crate calls against the published API definition
//! (`https://trillionagent.com/openapi.json`). Skipped, with a message, when the definition cannot
//! be fetched (offline, or the site is down), so it never fails a build for network reasons.

use std::time::Duration;

use ai_agents_marketplace::{CATEGORIES_PATH, ROLES_PATH, SEARCH_PATH};
use serde_json::Value;

const SPEC_URL: &str = "https://trillionagent.com/openapi.json";

fn fetch_spec() -> Option<Value> {
    let text = match ureq::get(SPEC_URL).timeout(Duration::from_secs(15)).call() {
        Ok(response) => response.into_string().ok()?,
        Err(error) => {
            eprintln!("skipping contract test, cannot fetch {SPEC_URL}: {error}");
            return None;
        }
    };
    serde_json::from_str(&text).ok()
}

#[test]
fn the_paths_this_crate_calls_are_get_operations_in_the_published_spec() {
    let Some(spec) = fetch_spec() else { return };
    for path in [SEARCH_PATH, CATEGORIES_PATH, ROLES_PATH] {
        assert!(
            spec["paths"][path]["get"].is_object(),
            "{path} is not a GET operation in the published API definition"
        );
    }
}

#[test]
fn search_still_takes_a_required_query_parameter() {
    let Some(spec) = fetch_spec() else { return };
    let parameters = spec["paths"][SEARCH_PATH]["get"]["parameters"]
        .as_array()
        .expect("search has parameters");
    assert!(
        parameters
            .iter()
            .any(|p| p["name"] == "query" && p["required"] == true),
        "search no longer has a required `query` parameter"
    );
}
