//! The client. It knows the host, the auth headers and the three endpoint paths, and nothing else:
//! responses are returned exactly as the API sends them.

use std::env;
use std::fmt;
use std::io::Read;
use std::time::Duration;

use serde_json::Value;

use crate::error::Error;

/// The one place the host lives. All calls go through the RapidAPI listing:
/// <https://rapidapi.com/trillionagent/api/ai-agents-marketplace>
pub const API_HOST: &str = "ai-agents-marketplace.p.rapidapi.com";

/// Path of the search endpoint. `tests/contract.rs` checks these against `/openapi.json`.
pub const SEARCH_PATH: &str = "/api/search";
/// Path of the categories endpoint.
pub const CATEGORIES_PATH: &str = "/api/categories";
/// Path of the roles endpoint.
pub const ROLES_PATH: &str = "/api/roles";

/// Environment variable read by [`Client::from_env`].
pub const API_KEY_ENV: &str = "AI_AGENTS_MARKETPLACE_API_KEY";

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BODY_BYTES: u64 = 10 * 1024 * 1024;

/// What a [`Transport`] hands back: the status and body of one HTTP reply.
#[derive(Debug, Clone)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Raw body bytes.
    pub body: Vec<u8>,
    /// The `Retry-After` header, if the reply had one.
    pub retry_after: Option<String>,
}

/// Sends one GET request. The default implementation uses HTTPS; tests (or callers that need a
/// proxy or their own HTTP stack) can supply another with [`Client::with_transport`].
///
/// An error status is an answer, not a failure: return it as a [`Response`]. Return `Err` only when
/// no reply was received (network error, timeout), with a short description.
pub trait Transport: Send + Sync {
    /// Perform `GET url` with the given headers.
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Response, String>;
}

struct UreqTransport;

impl Transport for UreqTransport {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Response, String> {
        let agent = ureq::AgentBuilder::new().timeout(timeout).build();
        let mut request = agent.get(url);
        for (name, value) in headers {
            request = request.set(name, value);
        }
        match request.call() {
            Ok(response) => read_response(response),
            Err(ureq::Error::Status(_, response)) => read_response(response),
            Err(ureq::Error::Transport(error)) => Err(error.to_string()),
        }
    }
}

fn read_response(response: ureq::Response) -> Result<Response, String> {
    let status = response.status();
    let retry_after = response.header("retry-after").map(str::to_owned);
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_BODY_BYTES)
        .read_to_end(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(Response {
        status,
        body,
        retry_after,
    })
}

/// A client for the AI Agents Marketplace API.
///
/// ```no_run
/// use ai_agents_marketplace::Client;
///
/// let client = Client::new("YOUR_RAPIDAPI_KEY")?;
/// let agents = client.search("customer support agent")?;
/// # Ok::<(), ai_agents_marketplace::Error>(())
/// ```
pub struct Client {
    api_key: String,
    timeout: Duration,
    transport: Box<dyn Transport>,
}

impl fmt::Debug for Client {
    // Never show the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client").field("host", &API_HOST).finish()
    }
}

impl Client {
    /// A client using the given RapidAPI key. Fails with [`Error::MissingApiKey`] if it is blank.
    pub fn new(api_key: impl Into<String>) -> Result<Client, Error> {
        let api_key = api_key.into();
        if api_key.trim().is_empty() {
            return Err(Error::MissingApiKey);
        }
        Ok(Client {
            api_key,
            timeout: DEFAULT_TIMEOUT,
            transport: Box::new(UreqTransport),
        })
    }

    /// A client using the key in the `AI_AGENTS_MARKETPLACE_API_KEY` environment variable.
    pub fn from_env() -> Result<Client, Error> {
        match env::var(API_KEY_ENV) {
            Ok(key) => Client::new(key),
            Err(_) => Err(Error::MissingApiKey),
        }
    }

    /// Set the timeout for each request (default 30 seconds).
    pub fn timeout(mut self, timeout: Duration) -> Client {
        self.timeout = timeout;
        self
    }

    /// Use a different [`Transport`], for example a fake in tests.
    pub fn with_transport(mut self, transport: impl Transport + 'static) -> Client {
        self.transport = Box::new(transport);
        self
    }

    /// Natural-language search; returns up to 10 matching agents, each as a JSON object with
    /// fields such as `id`, `name`, `provider`, `category`, `role`, `description`, `cost` and
    /// `address`.
    pub fn search(&self, query: &str) -> Result<Vec<Value>, Error> {
        let query = query.trim();
        if query.is_empty() {
            return Err(Error::EmptyQuery);
        }
        match self.get_json(SEARCH_PATH, Some(query))? {
            Value::Array(agents) => Ok(agents),
            _ => Err(Error::InvalidResponse(
                "Expected a list of agents from the search endpoint".to_owned(),
            )),
        }
    }

    /// Every category in the directory.
    pub fn categories(&self) -> Result<Vec<String>, Error> {
        self.get_strings(CATEGORIES_PATH)
    }

    /// Every role in the directory.
    pub fn roles(&self) -> Result<Vec<String>, Error> {
        self.get_strings(ROLES_PATH)
    }

    fn get_strings(&self, path: &str) -> Result<Vec<String>, Error> {
        let invalid = || Error::InvalidResponse(format!("Expected a list of names from {path}"));
        match self.get_json(path, None)? {
            Value::Array(items) => items
                .into_iter()
                .map(|item| match item {
                    Value::String(name) => Ok(name),
                    _ => Err(invalid()),
                })
                .collect(),
            _ => Err(invalid()),
        }
    }

    fn get_json(&self, path: &str, query: Option<&str>) -> Result<Value, Error> {
        let mut url = format!("https://{API_HOST}{path}");
        if let Some(query) = query {
            url.push_str("?query=");
            url.push_str(&percent_encode(query));
        }
        let user_agent = format!("ai-agents-marketplace-rust/{}", env!("CARGO_PKG_VERSION"));
        let headers = [
            ("X-RapidAPI-Key", self.api_key.as_str()),
            ("X-RapidAPI-Host", API_HOST),
            ("Accept", "application/json"),
            ("User-Agent", user_agent.as_str()),
        ];

        let response = self
            .transport
            .get(&url, &headers, self.timeout)
            .map_err(|message| Error::Connection(format!("Could not reach the API: {message}")))?;

        let status = response.status;
        if (200..300).contains(&status) {
            return serde_json::from_slice(&response.body).map_err(|_| {
                Error::InvalidResponse("The API returned something that is not JSON".to_owned())
            });
        }

        let message = error_message(&response.body)
            .unwrap_or_else(|| format!("The API answered with HTTP {status}"));
        match status {
            401 | 403 => Err(Error::Authentication { status, message }),
            429 => Err(Error::RateLimit {
                status,
                message,
                retry_after: response
                    .retry_after
                    .and_then(|value| value.trim().parse::<f64>().ok()),
            }),
            _ => Err(Error::Api { status, message }),
        }
    }
}

fn error_message(body: &[u8]) -> Option<String> {
    let data: Value = serde_json::from_slice(body).ok()?;
    let object = data.as_object()?;
    for field in ["message", "error", "detail"] {
        if let Some(Value::String(text)) = object.get(field) {
            return Some(text.clone());
        }
    }
    None
}

/// Percent-encode everything except the RFC 3986 unreserved characters.
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Seen = Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>;

    struct Fake {
        seen: Seen,
        reply: Result<Response, String>,
    }

    impl Transport for Fake {
        fn get(
            &self,
            url: &str,
            headers: &[(&str, &str)],
            _timeout: Duration,
        ) -> Result<Response, String> {
            let headers = headers
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect();
            self.seen.lock().unwrap().push((url.to_owned(), headers));
            self.reply.clone()
        }
    }

    fn client(reply: Result<Response, String>) -> (Client, Seen) {
        let seen: Seen = Arc::new(Mutex::new(Vec::new()));
        let transport = Fake {
            seen: Arc::clone(&seen),
            reply,
        };
        let client = Client::new("test-key").unwrap().with_transport(transport);
        (client, seen)
    }

    fn reply(status: u16, body: &str) -> Result<Response, String> {
        Ok(Response {
            status,
            body: body.as_bytes().to_vec(),
            retry_after: None,
        })
    }

    #[test]
    fn a_blank_key_is_refused() {
        assert!(matches!(Client::new(""), Err(Error::MissingApiKey)));
        assert!(matches!(Client::new("   "), Err(Error::MissingApiKey)));
    }

    #[test]
    fn search_sends_the_query_and_the_rapidapi_headers() {
        let (client, seen) = client(reply(200, "[]"));
        client.search("  customer support agent ").unwrap();

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let (url, headers) = &seen[0];
        assert_eq!(
            url,
            "https://ai-agents-marketplace.p.rapidapi.com/api/search?query=customer%20support%20agent"
        );
        let header = |name: &str| {
            headers
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(header("X-RapidAPI-Key"), Some("test-key"));
        assert_eq!(header("X-RapidAPI-Host"), Some(API_HOST));
        assert_eq!(header("Accept"), Some("application/json"));
        assert!(header("User-Agent")
            .unwrap()
            .starts_with("ai-agents-marketplace-rust/"));
    }

    #[test]
    fn special_characters_in_the_query_are_encoded() {
        let (client, seen) = client(reply(200, "[]"));
        client.search("a&b=c/é").unwrap();
        assert!(seen.lock().unwrap()[0]
            .0
            .ends_with("?query=a%26b%3Dc%2F%C3%A9"));
    }

    #[test]
    fn an_empty_query_never_calls_the_api() {
        let (client, seen) = client(reply(200, "[]"));
        assert!(matches!(client.search("   "), Err(Error::EmptyQuery)));
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn agents_come_back_as_sent_including_new_fields() {
        let (client, _) = client(reply(
            200,
            r#"[{"name":"Fin","address":"https://example.com","new_field":42}]"#,
        ));
        let agents = client.search("support").unwrap();
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0]["name"], "Fin");
        assert_eq!(agents[0]["new_field"], 42);
    }

    #[test]
    fn categories_and_roles_use_their_own_paths() {
        let (client, seen) = client(reply(200, r#"["Customer Service","Sales"]"#));
        assert_eq!(
            client.categories().unwrap(),
            vec!["Customer Service", "Sales"]
        );
        assert_eq!(client.roles().unwrap().len(), 2);
        let seen = seen.lock().unwrap();
        assert!(seen[0].0.ends_with("/api/categories"));
        assert!(seen[1].0.ends_with("/api/roles"));
    }

    #[test]
    fn a_wrong_shape_is_an_invalid_response() {
        let (client, _) = client(reply(200, r#"{"not":"a list"}"#));
        assert!(matches!(client.search("x"), Err(Error::InvalidResponse(_))));
        assert!(matches!(client.roles(), Err(Error::InvalidResponse(_))));
    }

    #[test]
    fn a_body_that_is_not_json_is_an_invalid_response() {
        let (client, _) = client(reply(200, "<html>oops</html>"));
        assert!(matches!(client.roles(), Err(Error::InvalidResponse(_))));
    }

    #[test]
    fn an_unsubscribed_key_is_an_authentication_error() {
        let (client, _) = client(reply(
            403,
            r#"{"message":"You are not subscribed to this API."}"#,
        ));
        match client.roles() {
            Err(Error::Authentication { status, message }) => {
                assert_eq!(status, 403);
                assert_eq!(message, "You are not subscribed to this API.");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn rate_limits_carry_the_retry_after_seconds() {
        let (client, _) = client(Ok(Response {
            status: 429,
            body: br#"{"message":"Too many requests"}"#.to_vec(),
            retry_after: Some("3".to_owned()),
        }));
        match client.roles() {
            Err(Error::RateLimit {
                status,
                retry_after,
                ..
            }) => {
                assert_eq!(status, 429);
                assert_eq!(retry_after, Some(3.0));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn other_error_statuses_get_a_default_message() {
        let (client, _) = client(reply(500, "not json"));
        match client.roles() {
            Err(error @ Error::Api { .. }) => {
                assert_eq!(error.status(), Some(500));
                assert_eq!(
                    error.to_string(),
                    "API error (HTTP 500): The API answered with HTTP 500"
                );
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn a_network_failure_is_a_connection_error() {
        let (client, _) = client(Err("timed out".to_owned()));
        match client.roles() {
            Err(Error::Connection(message)) => assert!(message.contains("timed out")),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn debug_output_never_shows_the_key() {
        let client = Client::new("super-secret-key").unwrap();
        assert!(!format!("{client:?}").contains("super-secret-key"));
    }
}
