![Laravel Rust Intercom](banners/laravel-rust-intercom.png)

# Laravel Rust Intercom

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-intercom?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-intercom/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-intercom/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-intercom/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-intercom?style=flat-square)](LICENSE.md)

[Intercom](https://www.intercom.com/) REST API client for [Laravel for Rust](https://laravel.com/rust): contacts, conversations, messages, companies, tags, articles, admins and events.

Rust port of [jeffersongoncalves/laravel-intercom](https://github.com/jeffersongoncalves/laravel-intercom). The collections share one `Resource` type (`list`, `get`, `create`, `update`, `delete`, `search`); actions such as replies, tagging and events sit on the client.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-intercom = { git = "https://github.com/jeffersongoncalves/laravel-rust-intercom" }
```

```rust
providers.add(laravel_rust_intercom::IntercomServiceProvider);
```

| Env | Default | |
|---|---|---|
| `INTERCOM_API_KEY` | empty | Access token (bearer) |
| `INTERCOM_API_VERSION` | `2.11` | `Intercom-Version` header |
| `INTERCOM_DEFAULT_PER_PAGE` | `15` | Page size of list calls |
| `INTERCOM_API_URL` | `https://api.intercom.io` | `https://api.eu.intercom.io` / `https://api.au.intercom.io` for other regions |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_intercom::{Intercom, Page};
use serde_json::json;

async fn support(intercom: Inject<Intercom>) -> laravel::Result<()> {
    let ann = intercom.contacts().create(json!({ "email": "ann@acme.com", "name": "Ann" })).await?;
    let found = intercom.contacts().search("email", "=", json!("ann@acme.com")).await?;
    let open = intercom.conversations().list(&Page::default()).await?;
    intercom.reply("CONVERSATION_ID", "<p>Thanks, on it!</p>", "ADMIN_ID").await?;
    intercom.track_event("upgraded-plan", "USER_ID", None, Some(json!({ "plan": "pro" }))).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `contacts()`, `conversations()`, `companies()`, `articles()`, `admins()`, `tags()` | `list(&Page)`, `get(id)`, `create(attrs)`, `update(id, attrs)`, `delete(id)`, `search(field, op, value)` |
| `create_tag(name)`, `tag_contact(contact, tag)`, `untag_contact(contact, tag)` | |
| `reply(conversation, body, admin)`, `close_conversation(conversation, admin, body)` | |
| `send_message(body, admin, user, "inapp" \| "email")` | |
| `track_event(name, user, created_at, metadata)`, `events(user, per_page)` | |

Creating a contact needs an `email` and defaults `role` to `user`. Every call returns the API's JSON as `serde_json::Value`; `get/post/put/delete` reach any other endpoint.

## Errors

`Result<Value, IntercomError>`: `InvalidArgument` (nothing was sent), `Api { status, message, body }` with Intercom's first error message, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
