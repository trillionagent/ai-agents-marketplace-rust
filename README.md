# AI Agents Marketplace for Rust

Rust client for the [AI Agents Marketplace](https://trillionagent.com/) API: search a directory of AI agents
across more than 500 human-equivalent roles using natural language, and list every category and role.

It is blocking (no async runtime) and returns the API's JSON exactly as it is sent.

## Install

```bash
cargo add ai-agents-marketplace
```

## Get an API key

The API is offered through RapidAPI. Subscribe on the
[AI Agents Marketplace listing](https://rapidapi.com/trillionagent/api/ai-agents-marketplace) and copy your
RapidAPI key. Keep the key out of your code and out of version control.

## Use

```rust
use ai_agents_marketplace::Client;

fn main() -> Result<(), ai_agents_marketplace::Error> {
    // Reads AI_AGENTS_MARKETPLACE_API_KEY; or use Client::new("your key")?
    let client = Client::from_env()?;

    for agent in client.search("customer support agent")? {
        println!(
            "{} - {} - {}",
            agent["name"].as_str().unwrap_or(""),
            agent["role"].as_str().unwrap_or(""),
            agent["address"].as_str().unwrap_or("")
        );
    }

    println!("{:?}", client.categories()?); // every category
    println!("{:?}", client.roles()?);      // every role
    Ok(())
}
```

| Method | Returns |
|---|---|
| `client.search(query)` | up to 10 matching agents (`Vec<Value>`; each has `id`, `name`, `provider`, `category`, `role`, `description`, `cost`, `address`) |
| `client.categories()` | `Vec<String>` of category names |
| `client.roles()` | `Vec<String>` of role names |

Agents are `serde_json::Value`s (re-exported as `ai_agents_marketplace::Value`), so new fields the API adds
later appear without a crate update.

## Errors

Every method returns `Result<_, ai_agents_marketplace::Error>`:

| Variant | When |
|---|---|
| `Authentication` | missing, wrong or unsubscribed key (HTTP 401/403) |
| `RateLimit` | plan limit reached (HTTP 429); `retry_after` holds the wait in seconds when given |
| `Connection` | network error or timeout (`.timeout(...)` defaults to 30 seconds) |
| `Api` | any other error status |
| `InvalidResponse` | a reply that is not the expected JSON |
| `MissingApiKey`, `EmptyQuery` | caught before the API is called |

`Error::status()` gives the HTTP status where there is one. The enum is `#[non_exhaustive]`.

## Links

- Website: <https://trillionagent.com/>
- API documentation: <https://ai-agents-marketplace.readme.io/docs/getting-started>
- n8n integration: <https://n8n.io/integrations/ai-agents-marketplace/>
- Source: <https://github.com/trillionagent/ai-agents-marketplace-rust>

## License

MIT
