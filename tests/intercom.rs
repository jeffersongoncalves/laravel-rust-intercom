use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_intercom::{Intercom, IntercomConfig, IntercomError, Page};
use serde_json::{Value, json};

fn intercom() -> Intercom {
    Intercom::new(IntercomConfig {
        api_key: "tok".into(),
        ..IntercomConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "type": "contact", "id": "c1" }));
            let intercom = intercom();
            intercom
                .contacts()
                .create(json!({ "email": "ann@acme.com" }))
                .await?;
            intercom
                .companies()
                .list(&Page {
                    starting_after: Some("abc".into()),
                    ..Page::default()
                })
                .await?;
            intercom
                .contacts()
                .search("email", "=", json!("ann@acme.com"))
                .await?;
            intercom.reply("42", "Hi!", "7").await?;
            intercom.track_event("signed-up", "u1", None, None).await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.intercom.io/contacts");
            assert_eq!(sent[0].header("authorization"), Some("Bearer tok"));
            assert_eq!(sent[0].header("intercom-version"), Some("2.11"));
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({ "email": "ann@acme.com", "role": "user" })
            );
            assert_eq!(
                sent[1].url(),
                "https://api.intercom.io/companies?per_page=15&starting_after=abc"
            );
            assert_eq!(
                sent[2].json::<Value>().unwrap(),
                json!({ "query": { "field": "email", "operator": "=", "value": "ann@acme.com" } })
            );
            assert_eq!(sent[3].json::<Value>().unwrap()["message_type"], "comment");
            assert!(
                sent[4].json::<Value>().unwrap()["created_at"]
                    .as_i64()
                    .unwrap()
                    > 1_700_000_000
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(401)
                    .json(json!({ "type": "error.list", "errors": [{ "code": "unauthorized", "message": "Access Token Invalid" }] })),
            );
            let intercom = intercom();
            assert!(matches!(
                intercom.contacts().create(json!({ "name": "Ann" })).await,
                Err(IntercomError::InvalidArgument(_))
            ));
            match intercom.admins().list(&Page::default()).await {
                Err(IntercomError::Api { status, message, .. }) => {
                    assert_eq!((status, message.as_str()), (401, "Access Token Invalid"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
