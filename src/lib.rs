//! Client for the [AI Agents Marketplace](https://trillionagent.com/) API: search a directory of
//! AI agents across more than 500 human-equivalent roles using natural language, and list every
//! category and role.
//!
//! The API is offered through RapidAPI. Subscribe on the
//! [listing](https://rapidapi.com/trillionagent/api/ai-agents-marketplace) and use your RapidAPI
//! key. Keep the key out of your code and out of version control.
//!
//! The client is blocking, has no async runtime, and returns the API's JSON exactly as it is sent
//! (agents are [`Value`]s), so new fields the API adds later appear without a new release.
//!
//! ```no_run
//! use ai_agents_marketplace::Client;
//!
//! // Reads the key from AI_AGENTS_MARKETPLACE_API_KEY; or use Client::new("your key").
//! let client = Client::from_env()?;
//!
//! for agent in client.search("customer support agent")? {
//!     println!(
//!         "{} - {}",
//!         agent["name"].as_str().unwrap_or(""),
//!         agent["address"].as_str().unwrap_or("")
//!     );
//! }
//!
//! println!("{} categories", client.categories()?.len());
//! println!("{} roles", client.roles()?.len());
//! # Ok::<(), ai_agents_marketplace::Error>(())
//! ```

mod client;
mod error;

pub use client::{
    Client, Response, Transport, API_HOST, API_KEY_ENV, CATEGORIES_PATH, ROLES_PATH, SEARCH_PATH,
};
pub use error::Error;
/// A JSON value, as returned for each agent. Re-exported from `serde_json`.
pub use serde_json::Value;
