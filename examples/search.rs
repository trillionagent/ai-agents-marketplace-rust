//! Search from the command line:
//!
//! ```text
//! AI_AGENTS_MARKETPLACE_API_KEY=... cargo run --example search -- "customer support agent"
//! ```

use ai_agents_marketplace::Client;

fn main() -> Result<(), ai_agents_marketplace::Error> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "customer support agent".to_owned());
    let client = Client::from_env()?;
    for agent in client.search(&query)? {
        println!(
            "{} - {} - {}",
            agent["name"].as_str().unwrap_or(""),
            agent["role"].as_str().unwrap_or(""),
            agent["address"].as_str().unwrap_or("")
        );
    }
    Ok(())
}
