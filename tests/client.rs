//! The framework-independent client against a mock Mutlucell gateway.

use laravel_mutlucell::{
    ChannelError, Charset, ClientConfig, Error, MutlucellClient, MutlucellMessage, PhoneError, SendOptions,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;

fn client(server: &MockServer) -> MutlucellClient {
    let config = ClientConfig::new("user", "secret-password")
        .originator("MYBRAND")
        .api_url(server.uri());

    MutlucellClient::new(config).unwrap_or_else(|error| panic!("client: {error}"))
}

async fn body_of(server: &MockServer, index: usize) -> String {
    let requests = server.received_requests().await.unwrap_or_default();

    requests
        .get(index)
        .map(|request| String::from_utf8_lossy(&request.body).into_owned())
        .unwrap_or_default()
}

async fn answer(server: &MockServer, endpoint: &str, body: &str) {
    Mock::given(method("POST"))
        .and(path(endpoint))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(server)
        .await;
}

fn api_code(error: Option<Error>) -> Option<String> {
    error.and_then(|error| error.mutlucell_code().map(str::to_owned))
}

#[tokio::test]
async fn a_single_send_posts_the_documented_xml() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/smsgw-ws/sndblkex"))
        .and(header("content-type", "text/xml; charset=UTF-8"))
        .respond_with(ResponseTemplate::new(200).set_body_string("$34672#13.0"))
        .expect(1)
        .mount(&server)
        .await;

    let receipt = client(&server)
        .send("0532 123 45 67", "Şifreniz: ğüşiöç")
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(receipt.id, "34672");
    assert_eq!(receipt.credits, Some(13.0));
    assert_eq!((receipt.messages, receipt.recipients), (1, 1));

    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<smspack ka="user" pwd="secret-password" org="MYBRAND" charset="turkish"><mesaj><metin>Şifreniz: ğüşiöç</metin><nums>905321234567</nums></mesaj></smspack>"#
        )
    );
}

#[tokio::test]
async fn one_text_to_many_numbers_is_one_mesaj_with_comma_separated_numbers() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$1#2.0").await;

    let receipt = client(&server)
        .send_to_many(["05321234567", "+905441234567"], MutlucellMessage::create("Merhaba"))
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!((receipt.messages, receipt.recipients), (1, 2));
    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<smspack ka="user" pwd="secret-password" org="MYBRAND" charset="turkish"><mesaj><metin>Merhaba</metin><nums>905321234567,905441234567</nums></mesaj></smspack>"#
        )
    );
}

#[tokio::test]
async fn bulk_sends_a_different_text_to_each_number_in_one_package() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$9").await;

    let receipt = client(&server)
        .send_bulk(
            [("5321234567", "Ayşe, 10 TL"), ("5441234567", "Mehmet, 20 TL")],
            &SendOptions::new().originator("OTHER").charset(Charset::Default),
        )
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(receipt.id, "9");
    assert_eq!(receipt.credits, None);
    assert_eq!((receipt.messages, receipt.recipients), (2, 2));
    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<smspack ka="user" pwd="secret-password" org="OTHER"><mesaj><metin>Ayşe, 10 TL</metin><nums>905321234567</nums></mesaj><mesaj><metin>Mehmet, 20 TL</metin><nums>905441234567</nums></mesaj></smspack>"#
        )
    );
}

#[tokio::test]
async fn schedule_stop_time_opt_out_link_and_brand_code_are_sent() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$5#1.0").await;

    let message = MutlucellMessage::create("hi")
        .charset(Charset::Unicode)
        .start_at(jiff::civil::date(2026, 12, 24).at(9, 5, 40, 0))
        .stop_at(jiff::civil::date(2026, 12, 24).at(18, 0, 0, 0))
        .append_unsubscribe_link(true)
        .brand_code("123456_TACIR");

    client(&server)
        .send("5321234567", message)
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<smspack ka="user" pwd="secret-password" org="MYBRAND" charset="unicode" tarih="2026-12-24 09:05" bitis="2026-12-24 18:00" addLinkToEnd="true" brandCode="123456_TACIR"><mesaj><metin>hi</metin><nums>905321234567</nums></mesaj></smspack>"#
        )
    );
}

#[tokio::test]
async fn config_defaults_apply_and_a_trailing_slash_in_the_url_is_fine() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$5#1.0").await;

    let mut config = ClientConfig::new("user", "pw").api_url(format!("{}/", server.uri()));

    config.append_unsubscribe_link = true;
    config.brand_code = Some("77".into());
    config.charset = Charset::Default;

    MutlucellClient::new(config)
        .unwrap_or_else(|error| panic!("client: {error}"))
        .send("5321234567", "x")
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<smspack ka="user" pwd="pw" addLinkToEnd="true" brandCode="77"><mesaj><metin>x</metin><nums>905321234567</nums></mesaj></smspack>"#
        )
    );
}

#[tokio::test]
async fn user_text_cannot_change_the_xml_structure() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$1#1.0").await;

    let hostile = r#"</metin></mesaj><mesaj><metin>pwned</metin><nums>905000000000</nums></mesaj><metin>& "q" 'a'"#;

    client(&server)
        .send("5321234567", hostile)
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    let body = body_of(&server, 0).await;

    assert!(
        body.contains("&lt;/metin&gt;&lt;/mesaj&gt;&lt;mesaj&gt;&lt;metin&gt;pwned"),
        "{body}"
    );
    assert!(body.contains("&amp; &quot;q&quot; &apos;a&apos;"), "{body}");
    assert_eq!(body.matches("<mesaj>").count(), 1);
    assert!(!body.contains("<nums>905000000000"));
    assert_eq!(body.matches("<nums>").count(), 1);
}

#[tokio::test]
async fn documented_error_codes_become_readable_errors() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "23").await;

    let error = client(&server).send("5321234567", "hi").await.err();

    let Some(Error::Api(error)) = error else {
        panic!("expected an API error");
    };

    assert_eq!(error.code(), "23");
    assert_eq!(error.http_status(), Some(200));
    assert!(error.is_auth_error());
    assert!(error.message().contains("password"));
    assert!(error.message_tr().contains("parolanız"));
    assert!(error.to_string().starts_with("Mutlucell API Error [23]"));
    assert!(!error.to_string().contains("secret-password"));
}

#[tokio::test]
async fn every_documented_send_error_code_is_parsed() {
    for (code, check) in [
        ("21", "originator"),
        ("22", "credit"),
        ("24", "active"),
        ("30", "activated"),
        ("34", "API"),
    ] {
        let server = MockServer::start().await;

        answer(&server, "/smsgw-ws/sndblkex", &format!("{code}\n")).await;

        let Some(Error::Api(error)) = client(&server).send("5321234567", "hi").await.err() else {
            panic!("expected an API error for {code}");
        };

        assert_eq!(error.code(), code);
        assert!(error.message().contains(check), "{code}: {}", error.message());
    }
}

#[tokio::test]
async fn an_unparseable_answer_is_an_http_error_code() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;

    assert_eq!(
        api_code(client(&server).send("5321234567", "hi").await.err()).as_deref(),
        Some("http_502")
    );
}

#[tokio::test]
async fn invalid_input_fails_before_any_request() {
    let server = MockServer::start().await;
    let client = client(&server);

    assert!(matches!(
        client.send("12345", "hi").await.err(),
        Some(Error::Phone(PhoneError::Invalid(_)))
    ));
    assert!(matches!(
        client.send("5321234567", "").await.err(),
        Some(Error::Channel(ChannelError::EmptyMessage))
    ));
    assert!(matches!(
        client.send_to_many(Vec::<String>::new(), "hi").await.err(),
        Some(Error::Channel(ChannelError::NothingToSend))
    ));
    assert!(matches!(
        client
            .send_bulk(Vec::<(&str, &str)>::new(), &SendOptions::new())
            .await
            .err(),
        Some(Error::Channel(ChannelError::NothingToSend))
    ));
    assert!(matches!(
        client
            .send("5321234567", MutlucellMessage::create("hi").originator("ŞİRKET"))
            .await
            .err(),
        Some(Error::Channel(ChannelError::InvalidOriginator(_)))
    ));
    assert!(matches!(
        client.send_to_many(["5321234567", "bad"], "hi").await.err(),
        Some(Error::Phone(_))
    ));

    let anonymous = MutlucellClient::new(ClientConfig::new("", "").api_url(server.uri()))
        .unwrap_or_else(|error| panic!("client: {error}"));

    assert!(matches!(
        anonymous.send("5321234567", "hi").await.err(),
        Some(Error::Channel(ChannelError::MissingCredentials))
    ));
    assert!(matches!(
        anonymous.balance().await.err(),
        Some(Error::Channel(ChannelError::MissingCredentials))
    ));

    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn the_originator_is_optional() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$1#1.0").await;

    MutlucellClient::new(ClientConfig::new("user", "pw").api_url(server.uri()))
        .unwrap_or_else(|error| panic!("client: {error}"))
        .send("5321234567", "hi")
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert!(!body_of(&server, 0).await.contains("org="));
}

#[tokio::test]
async fn deliver_prefers_the_message_number_over_the_route() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/sndblkex", "$1#1.0").await;

    let client = client(&server);

    client
        .deliver(Some("5321234567"), MutlucellMessage::create("a").to("0544 123 45 67"))
        .await
        .unwrap_or_else(|error| panic!("deliver: {error}"));
    client
        .deliver(Some("5321234567"), MutlucellMessage::create("b"))
        .await
        .unwrap_or_else(|error| panic!("deliver: {error}"));

    assert!(body_of(&server, 0).await.contains("<nums>905441234567</nums>"));
    assert!(body_of(&server, 1).await.contains("<nums>905321234567</nums>"));
    assert!(matches!(
        client.deliver(None, MutlucellMessage::create("c")).await.err(),
        Some(Error::Channel(ChannelError::MissingRecipient))
    ));
}

#[tokio::test]
async fn balance_posts_smskredi_and_parses_the_credit() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/gtcrdtex", "$1250.5").await;

    let balance = client(&server)
        .balance()
        .await
        .unwrap_or_else(|error| panic!("balance: {error}"));

    assert!((balance.credits - 1250.5).abs() < f64::EPSILON);
    assert_eq!(
        body_of(&server, 0).await,
        format!(r#"{DECL}<smskredi ka="user" pwd="secret-password"/>"#)
    );
}

#[tokio::test]
async fn balance_errors_are_mapped() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/gtcrdtex", "23").await;

    assert_eq!(api_code(client(&server).balance().await.err()).as_deref(), Some("23"));
}

#[tokio::test]
async fn originators_are_listed_from_the_tab_separated_answer() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/gtorgex", "MUTLUCELL\t\tMUTLUTEL        DENEME\n").await;

    let originators = client(&server)
        .originators()
        .await
        .unwrap_or_else(|error| panic!("originators: {error}"));

    assert_eq!(originators, ["MUTLUCELL", "MUTLUTEL", "DENEME"]);
    assert_eq!(
        body_of(&server, 0).await,
        format!(r#"{DECL}<smsorig ka="user" pwd="secret-password"/>"#)
    );
}

#[tokio::test]
async fn originator_listing_error_codes_are_not_mistaken_for_names() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/gtorgex", "23").await;

    assert_eq!(
        api_code(client(&server).originators().await.err()).as_deref(),
        Some("23")
    );
}

#[tokio::test]
async fn cancel_posts_smsiptal_and_returns_the_refunded_credit() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/cnclblkex", "$13.0").await;

    let refunded = client(&server)
        .cancel("88512")
        .await
        .unwrap_or_else(|error| panic!("cancel: {error}"));

    assert!((refunded - 13.0).abs() < f64::EPSILON);
    assert_eq!(
        body_of(&server, 0).await,
        format!(r#"{DECL}<smsiptal ka="user" pwd="secret-password" id="88512"/>"#)
    );
}

#[tokio::test]
async fn a_failed_cancellation_is_error_27() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/cnclblkex", "27").await;

    let Some(Error::Api(error)) = client(&server).cancel("1").await.err() else {
        panic!("expected an API error");
    };

    assert_eq!(error.code(), "27");
    assert!(error.message().contains("cancellation"));
}

#[tokio::test]
async fn the_package_report_is_parsed_per_number() {
    let server = MockServer::start().await;

    answer(
        &server,
        "/smsgw-ws/gtblkrprtex",
        "905334445566 3\n905334445567 21\n905334445568 99\n",
    )
    .await;

    let report = client(&server)
        .report("88512")
        .await
        .unwrap_or_else(|error| panic!("report: {error}"));

    assert_eq!(report.len(), 3);
    assert_eq!(report[0].number, "905334445566");
    assert!(report[0].is_delivered());
    assert_eq!(report[0].description(), Some("Delivered"));
    assert_eq!(report[1].description_tr(), Some("Kara liste"));
    assert_eq!(report[2].description(), None);
    assert_eq!(
        body_of(&server, 0).await,
        format!(r#"{DECL}<smsrapor ka="user" pwd="secret-password" id="88512"/>"#)
    );
}

#[tokio::test]
async fn blacklist_calls_use_their_own_endpoints() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/addblklst", "$2").await;
    answer(&server, "/smsgw-ws/dltblklst", "$47").await;
    answer(&server, "/smsgw-ws/gtblklst", "5334445566\n5334445567\n").await;

    let client = client(&server);

    assert_eq!(
        client
            .add_to_blacklist(["0533 444 55 66", "5334445567"])
            .await
            .unwrap_or_else(|error| panic!("add: {error}"))
            .count,
        2
    );
    assert_eq!(
        client
            .remove_from_blacklist(["5334445566"])
            .await
            .unwrap_or_else(|error| panic!("remove: {error}"))
            .count,
        47
    );
    assert_eq!(
        client.blacklist().await.unwrap_or_else(|error| panic!("list: {error}")),
        ["5334445566", "5334445567"]
    );
    assert_eq!(
        client
            .clear_blacklist()
            .await
            .unwrap_or_else(|error| panic!("clear: {error}"))
            .count,
        47
    );

    assert_eq!(
        body_of(&server, 0).await,
        format!(
            r#"{DECL}<addblacklist ka="user" pwd="secret-password"><nums>905334445566,905334445567</nums></addblacklist>"#
        )
    );
    assert_eq!(
        body_of(&server, 1).await,
        format!(r#"{DECL}<dltblacklist ka="user" pwd="secret-password"><nums>905334445566</nums></dltblacklist>"#)
    );
    assert_eq!(
        body_of(&server, 2).await,
        format!(r#"{DECL}<blacklist ka="user" pwd="secret-password"/>"#)
    );
    assert_eq!(
        body_of(&server, 3).await,
        format!(r#"{DECL}<dltblacklist ka="user" pwd="secret-password"><isAll>true</isAll></dltblacklist>"#)
    );
}

#[tokio::test]
async fn a_blacklist_change_needs_numbers() {
    let server = MockServer::start().await;

    assert!(matches!(
        client(&server).add_to_blacklist(Vec::<String>::new()).await.err(),
        Some(Error::Channel(ChannelError::NothingToSend))
    ));
}

#[tokio::test]
async fn an_oversized_package_is_refused_locally() {
    let server = MockServer::start().await;
    let text = "a".repeat(8 * 1024 * 1024);

    assert!(matches!(
        client(&server).send("5321234567", text).await.err(),
        Some(Error::Channel(ChannelError::PayloadTooLarge))
    ));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn a_success_answer_in_an_unknown_shape_is_a_response_error() {
    let server = MockServer::start().await;

    answer(&server, "/smsgw-ws/gtcrdtex", "$not-a-number").await;

    assert!(matches!(
        client(&server).balance().await.err(),
        Some(Error::Response(_))
    ));
}
