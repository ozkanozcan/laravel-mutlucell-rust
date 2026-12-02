//! The Laravel Rust integration: provider, config section, container, channel and `mutlucell:test`.
#![cfg(feature = "laravel")]

use std::sync::Arc;

use laravel::foundation::ApplicationBuilder;
use laravel::notification;
use laravel::notification::Receives;
use laravel::testing::prelude::*;
use laravel_mutlucell::{
    Charset, Mutlucell, MutlucellClient, MutlucellConfig, MutlucellMessage, MutlucellServiceProvider,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PASSWORD: &str = "secret-password";

struct User {
    name: &'static str,
    phone: Option<&'static str>,
}

impl Receives<Mutlucell> for User {
    fn route(&self) -> Option<String> {
        self.phone.map(str::to_owned)
    }
}

struct Shipped {
    order: &'static str,
}

#[notification]
impl Shipped {
    #[via(Mutlucell)]
    fn mutlucell(&self, user: &User) -> MutlucellMessage {
        MutlucellMessage::create(format!("{}, {} yola çıktı", user.name, self.order))
    }
}

struct Overridden;

#[notification]
impl Overridden {
    #[via(Mutlucell)]
    fn mutlucell(&self, _user: &User) -> MutlucellMessage {
        MutlucellMessage::create("Hi").to("0544 123 45 67")
    }
}

struct Empty;

#[notification]
impl Empty {
    #[via(Mutlucell)]
    fn mutlucell(&self, _user: &User) -> MutlucellMessage {
        MutlucellMessage::new()
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(MutlucellServiceProvider);
        })
        .with_envs([
            ("MUTLUCELL_USERNAME", "user"),
            ("MUTLUCELL_PASSWORD", PASSWORD),
            ("MUTLUCELL_ORIGINATOR", "MYBRAND"),
        ])
}

fn mocked(server: &MockServer) -> ApplicationBuilder {
    configure().with_env("MUTLUCELL_API_URL", server.uri())
}

fn create() -> Application {
    configure().create()
}

fn accepted() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_string("$321#1.0")
}

async fn body_of(server: &MockServer, index: usize) -> String {
    let requests = server.received_requests().await.unwrap_or_default();

    requests
        .get(index)
        .map(|request| String::from_utf8_lossy(&request.body).into_owned())
        .unwrap_or_default()
}

#[laravel::test(app = create)]
async fn the_client_is_resolved_from_the_container(app: Application) -> laravel::Result<()> {
    let client = app.resolve::<MutlucellClient>().await;

    assert_eq!(client.config().username, "user");
    assert_eq!(client.config().originator.as_deref(), Some("MYBRAND"));

    Ok(())
}

#[laravel::test(app = create)]
async fn the_client_is_a_singleton(app: Application) -> laravel::Result<()> {
    let first: Arc<MutlucellClient> = app.resolve::<MutlucellClient>().await.into();
    let second: Arc<MutlucellClient> = app.resolve::<MutlucellClient>().await.into();

    assert!(Arc::ptr_eq(&first, &second));

    Ok(())
}

#[laravel::test]
async fn the_config_section_reads_the_environment_variables() {
    let app = configure()
        .with_envs([
            ("MUTLUCELL_CHARSET", "unicode"),
            ("MUTLUCELL_APPEND_UNSUBSCRIBE_LINK", "true"),
            ("MUTLUCELL_BRAND_CODE", "123456"),
            ("MUTLUCELL_API_URL", "https://mirror.example"),
            ("MUTLUCELL_TIMEOUT", "5"),
            ("MUTLUCELL_CONNECT_TIMEOUT", "2"),
            ("MUTLUCELL_LOGGING", "true"),
        ])
        .create();

    let section = app.config().section::<MutlucellConfig>().clone();
    let settings = section.client_config();

    assert_eq!(settings.username, "user");
    assert_eq!(settings.charset, Charset::Unicode);
    assert!(settings.append_unsubscribe_link);
    assert_eq!(settings.brand_code.as_deref(), Some("123456"));
    assert_eq!(settings.api_url, "https://mirror.example");
    assert_eq!(settings.timeout.as_secs(), 5);
    assert_eq!(settings.connect_timeout.as_secs(), 2);
    assert!(settings.logging);
    assert!(!format!("{section:?}").contains(PASSWORD));
}

#[laravel::test]
async fn the_config_section_has_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(MutlucellServiceProvider);
        })
        .create();

    let settings = app.config().section::<MutlucellConfig>().client_config();

    assert_eq!(settings.username, "");
    assert_eq!(settings.originator, None);
    assert_eq!(settings.charset, Charset::Turkish);
    assert!(!settings.append_unsubscribe_link);
    assert_eq!(settings.api_url, "https://smsgw.mutlucell.com");
    assert_eq!(settings.timeout.as_secs(), 30);
    assert!(!settings.logging);
}

#[laravel::test(app = create)]
async fn the_channel_sends_the_notification_message_to_the_notifiable(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = notification::fake();
    let user = User {
        name: "Ayşe",
        phone: Some("0532 123 45 67"),
    };

    notification::to(&user).send(Shipped { order: "A-1" }).await?;

    fake.assert_sent_to::<Shipped>(&user);
    fake.assert_sent_to_where::<Shipped>(&user, |sent| {
        sent.message::<Mutlucell>()
            .is_some_and(|message| message.get_text() == Some("Ayşe, A-1 yola çıktı"))
    });

    Ok(())
}

#[laravel::test(app = create)]
async fn a_notifiable_without_a_route_is_skipped(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = notification::fake();
    let user = User {
        name: "Ayşe",
        phone: None,
    };

    notification::to(&user).send(Shipped { order: "A-1" }).await?;

    fake.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_real_send_posts_to_the_normalized_number() -> laravel::Result<()> {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/smsgw-ws/sndblkex"))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("+90 532 123 45 67"),
    };

    app.scope(async || notification::to(&user).send(Shipped { order: "A-1" }).await)
        .await?;

    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><smspack ka="user" pwd="{PASSWORD}" org="MYBRAND" charset="turkish"><mesaj><metin>Ayşe, A-1 yola çıktı</metin><nums>905321234567</nums></mesaj></smspack>"#
        )
    );

    Ok(())
}

#[laravel::test]
async fn the_message_number_wins_over_the_route() -> laravel::Result<()> {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(accepted())
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("5321234567"),
    };

    app.scope(async || notification::to(&user).send(Overridden).await)
        .await?;

    assert!(body_of(&server, 0).await.contains("<nums>905441234567</nums>"));

    Ok(())
}

#[laravel::test]
async fn an_invalid_number_fails_before_calling_mutlucell() {
    let server = MockServer::start().await;
    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("12345"),
    };

    let result = app
        .scope(async || notification::to(&user).send(Shipped { order: "A-1" }).await)
        .await;

    assert!(result.is_err_and(|error| error.to_string().contains("not a valid Turkish mobile number")));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[laravel::test]
async fn a_message_without_text_is_refused_where_it_is_built() {
    let app = configure().create();
    let user = User {
        name: "Ayşe",
        phone: Some("5321234567"),
    };

    let result = app.scope(async || notification::to(&user).send(Empty).await).await;

    assert!(result.is_err_and(|error| error.to_string().contains("needs text")));
}

#[laravel::test]
async fn the_test_command_reports_credit_originators_and_sends_a_message() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/smsgw-ws/gtcrdtex"))
        .respond_with(ResponseTemplate::new(200).set_body_string("$42"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/smsgw-ws/gtorgex"))
        .respond_with(ResponseTemplate::new(200).set_body_string("MYBRAND\tDENEME"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/smsgw-ws/sndblkex"))
        .respond_with(accepted())
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("mutlucell:test --to=05321234567 --message=hello")
        .await
        .assert_successful()
        .assert_output_contains("Credits: 42")
        .assert_output_contains("Originators: MYBRAND, DENEME")
        .assert_error_output_contains("successfully");

    let requests = server.received_requests().await.unwrap_or_default();
    let sent = requests
        .iter()
        .find(|request| request.url.path() == "/smsgw-ws/sndblkex")
        .map(|request| String::from_utf8_lossy(&request.body).into_owned())
        .unwrap_or_default();

    assert!(sent.contains("<metin>hello</metin>"), "{sent}");
}

#[laravel::test]
async fn the_test_command_skips_sending_without_a_number() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("$1"))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("mutlucell:test")
        .await
        .assert_successful()
        .assert_error_output_contains("No number provided");

    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .all(|request| request.url.path() != "/smsgw-ws/sndblkex")
    );
}

#[laravel::test]
async fn the_test_command_fails_when_mutlucell_rejects_the_credentials() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("23"))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("mutlucell:test")
        .await
        .assert_failed()
        .assert_error_output_contains("Could not connect to Mutlucell");
}

#[laravel::test]
async fn the_test_command_fails_when_the_message_is_refused() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/smsgw-ws/gtcrdtex"))
        .respond_with(ResponseTemplate::new(200).set_body_string("$1"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/smsgw-ws/gtorgex"))
        .respond_with(ResponseTemplate::new(200).set_body_string("MYBRAND"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/smsgw-ws/sndblkex"))
        .respond_with(ResponseTemplate::new(200).set_body_string("21"))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("mutlucell:test --to=5321234567")
        .await
        .assert_failed()
        .assert_error_output_contains("Failed to send test SMS");
}
