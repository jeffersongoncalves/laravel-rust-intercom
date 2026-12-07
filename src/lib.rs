//! Intercom REST API client for Laravel for Rust: contacts, conversations, messages, companies,
//! tags, articles, admins and events.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use laravel::time::Timestamp;
use serde_json::{Map, Value, json};

/// Package config, read from `INTERCOM_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntercomConfig {
    /// Access token, `INTERCOM_API_KEY`.
    pub api_key: String,
    /// `Intercom-Version` header, `INTERCOM_API_VERSION`, default `2.11`.
    pub api_version: String,
    /// Page size of list calls, `INTERCOM_DEFAULT_PER_PAGE`, default 15.
    pub default_per_page: u32,
    /// `INTERCOM_API_URL`, default `https://api.intercom.io` (EU: `https://api.eu.intercom.io`).
    pub api_url: String,
}

impl Default for IntercomConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            api_version: "2.11".into(),
            default_per_page: 15,
            api_url: "https://api.intercom.io".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum IntercomError {
    /// A required attribute is missing; nothing was sent.
    InvalidArgument(&'static str),
    /// Intercom refused the call: its first error's `message`, the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for IntercomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Intercom request failed: {error}"),
        }
    }
}

impl std::error::Error for IntercomError {}

pub type Result<T> = std::result::Result<T, IntercomError>;

/// Cursor paging: `per_page` (default from config) and `starting_after`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub per_page: Option<u32>,
    pub starting_after: Option<String>,
}

/// Intercom REST API client.
#[derive(Debug, Clone, Default)]
pub struct Intercom {
    config: IntercomConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Intercom {
    #[must_use]
    pub fn new(config: IntercomConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .token(&self.config.api_key)
            .accept_json()
            .header("Intercom-Version", &self.config.api_version);
        let response = request(pending).send().await.map_err(IntercomError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["errors"][0]["message"].as_str().map_or_else(
                || format!("Intercom API error (HTTP {status})."),
                str::to_owned,
            );
            return Err(IntercomError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.put(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    #[must_use]
    pub const fn contacts(&self) -> Resource<'_> {
        Resource(self, "contacts")
    }

    #[must_use]
    pub const fn conversations(&self) -> Resource<'_> {
        Resource(self, "conversations")
    }

    #[must_use]
    pub const fn companies(&self) -> Resource<'_> {
        Resource(self, "companies")
    }

    #[must_use]
    pub const fn articles(&self) -> Resource<'_> {
        Resource(self, "articles")
    }

    #[must_use]
    pub const fn admins(&self) -> Resource<'_> {
        Resource(self, "admins")
    }

    #[must_use]
    pub const fn tags(&self) -> Resource<'_> {
        Resource(self, "tags")
    }

    pub async fn create_tag(&self, name: &str) -> Result<Value> {
        self.post("/tags", json!({ "name": name })).await
    }

    pub async fn tag_contact(&self, contact_id: &str, tag_id: &str) -> Result<Value> {
        self.post(
            &format!("/contacts/{contact_id}/tags"),
            json!({ "id": tag_id }),
        )
        .await
    }

    pub async fn untag_contact(&self, contact_id: &str, tag_id: &str) -> Result<Value> {
        self.delete(&format!("/contacts/{contact_id}/tags/{tag_id}"))
            .await
    }

    /// Admin reply (comment) on a conversation.
    pub async fn reply(&self, conversation_id: &str, body: &str, admin_id: &str) -> Result<Value> {
        self.post(
            &format!("/conversations/{conversation_id}/reply"),
            json!({ "message_type": "comment", "type": "admin", "admin_id": admin_id, "body": body }),
        )
        .await
    }

    pub async fn close_conversation(
        &self,
        conversation_id: &str,
        admin_id: &str,
        body: &str,
    ) -> Result<Value> {
        self.post(
            &format!("/conversations/{conversation_id}/parts"),
            json!({ "message_type": "close", "type": "admin", "admin_id": admin_id, "body": body }),
        )
        .await
    }

    /// Admin-initiated message to a user; `kind` is `inapp` or `email`.
    pub async fn send_message(
        &self,
        body: &str,
        admin_id: &str,
        to_user: &str,
        kind: &str,
    ) -> Result<Value> {
        self.post(
            "/messages",
            json!({
                "message_type": kind,
                "body": body,
                "from": { "type": "admin", "id": admin_id },
                "to": { "type": "user", "id": to_user },
            }),
        )
        .await
    }

    /// Track an event for a user; `created_at` defaults to now (Unix seconds).
    pub async fn track_event(
        &self,
        name: &str,
        user_id: &str,
        created_at: Option<i64>,
        metadata: Option<Value>,
    ) -> Result<Value> {
        let mut body = json!({
            "event_name": name,
            "user_id": user_id,
            "created_at": created_at.unwrap_or_else(|| Timestamp::now().as_second()),
        });
        if let Some(metadata) = metadata {
            body["metadata"] = metadata;
        }
        self.post("/events", body).await
    }

    pub async fn events(&self, user_id: &str, per_page: Option<u32>) -> Result<Value> {
        let mut query = vec![("type", "user".to_owned()), ("user_id", user_id.to_owned())];
        if let Some(per_page) = per_page {
            query.push(("per_page", per_page.to_string()));
        }
        self.get("/events", query).await
    }
}

/// One REST collection (`/contacts`, `/companies`, ...).
pub struct Resource<'a>(&'a Intercom, &'static str);

#[allow(clippy::missing_errors_doc)]
impl Resource<'_> {
    pub async fn list(&self, page: &Page) -> Result<Value> {
        let mut query = vec![(
            "per_page",
            page.per_page
                .unwrap_or(self.0.config.default_per_page)
                .to_string(),
        )];
        if let Some(after) = &page.starting_after {
            query.push(("starting_after", after.clone()));
        }
        self.0.get(&format!("/{}", self.1), query).await
    }

    pub async fn get(&self, id: impl fmt::Display) -> Result<Value> {
        self.0.get(&format!("/{}/{id}", self.1), Vec::new()).await
    }

    /// Contacts need `email` (`role` defaults to `user`); companies need `company_id`; articles
    /// need `title` and `author_id`.
    pub async fn create(&self, attributes: Value) -> Result<Value> {
        let mut attributes = match attributes {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        if self.1 == "contacts" {
            if !attributes
                .get("email")
                .and_then(Value::as_str)
                .is_some_and(|e| !e.is_empty())
            {
                return Err(IntercomError::InvalidArgument(
                    "The \"email\" attribute is required.",
                ));
            }
            attributes.entry("role").or_insert_with(|| json!("user"));
        }
        self.0
            .post(&format!("/{}", self.1), Value::Object(attributes))
            .await
    }

    pub async fn update(&self, id: impl fmt::Display, attributes: Value) -> Result<Value> {
        self.0.put(&format!("/{}/{id}", self.1), attributes).await
    }

    pub async fn delete(&self, id: impl fmt::Display) -> Result<Value> {
        self.0.delete(&format!("/{}/{id}", self.1)).await
    }

    /// Simple search (contacts, conversations): `field operator value`, e.g. `("email", "=", ..)`.
    pub async fn search(&self, field: &str, operator: &str, value: Value) -> Result<Value> {
        self.0
            .post(
                &format!("/{}/search", self.1),
                json!({ "query": { "field": field, "operator": operator, "value": value } }),
            )
            .await
    }
}

/// Reads `INTERCOM_*` and registers a shared [`Intercom`] (`Inject<Intercom>`).
pub struct IntercomServiceProvider;

impl ServiceProvider for IntercomServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = IntercomConfig::default();
        let filled = |key: &str| env.get::<String>(key).filter(|v| !v.is_empty());
        config.set(IntercomConfig {
            api_key: filled("INTERCOM_API_KEY").unwrap_or_default(),
            api_version: filled("INTERCOM_API_VERSION").unwrap_or(defaults.api_version),
            default_per_page: env
                .get("INTERCOM_DEFAULT_PER_PAGE")
                .unwrap_or(defaults.default_per_page),
            api_url: filled("INTERCOM_API_URL").unwrap_or(defaults.api_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<IntercomConfig>().clone();
        app.instance(Intercom::new(config));
    }
}
