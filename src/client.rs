//! The Mutlucell XML gateway client (`MutlucellClient`).

use std::fmt;
use std::sync::Once;
use std::time::Duration;

use jiff::civil::DateTime;
use serde::Serialize;

use crate::error::{ApiError, ChannelError, Error, Result};
use crate::message::{Charset, MutlucellMessage, SendOptions};
use crate::messages;
use crate::phone::PhoneNumber;
use crate::xml::{self, Node};

/// The public Mutlucell SMS gateway base URL.
pub const DEFAULT_API_URL: &str = "https://smsgw.mutlucell.com";

/// The documented size limit of one XML request.
const MAX_XML_BYTES: usize = 8 * 1024 * 1024;

const SEND: &str = "/smsgw-ws/sndblkex";
const CANCEL: &str = "/smsgw-ws/cnclblkex";
const BALANCE: &str = "/smsgw-ws/gtcrdtex";
const ORIGINATORS: &str = "/smsgw-ws/gtorgex";
const REPORT: &str = "/smsgw-ws/gtblkrprtex";
const BLACKLIST: &str = "/smsgw-ws/gtblklst";
const BLACKLIST_ADD: &str = "/smsgw-ws/addblklst";
const BLACKLIST_DELETE: &str = "/smsgw-ws/dltblklst";

/// Settings of a [`MutlucellClient`]; the equivalent of `config/mutlucell.php`.
#[derive(Clone)]
pub struct ClientConfig {
    /// Account username (`ka`, `MUTLUCELL_USERNAME`).
    pub username: String,
    /// Account password or API key (`pwd`, `MUTLUCELL_PASSWORD`).
    pub password: String,
    /// Default originator, the sender name (`org`, `MUTLUCELL_ORIGINATOR`).
    pub originator: Option<String>,
    /// Default character set (`MUTLUCELL_CHARSET`).
    pub charset: Charset,
    /// Append the opt-out link to every message (`addLinkToEnd`, `MUTLUCELL_APPEND_UNSUBSCRIBE_LINK`).
    pub append_unsubscribe_link: bool,
    /// IYS brand code for commercial messages (`brandCode`, `MUTLUCELL_BRAND_CODE`).
    pub brand_code: Option<String>,
    /// API base URL, overridable for proxies and tests (`MUTLUCELL_API_URL`).
    pub api_url: String,
    /// Total request timeout (`MUTLUCELL_TIMEOUT`).
    pub timeout: Duration,
    /// Connect timeout (`MUTLUCELL_CONNECT_TIMEOUT`).
    pub connect_timeout: Duration,
    /// Optional proxy URL (`MUTLUCELL_PROXY`).
    pub proxy: Option<String>,
    /// Emit a `tracing` debug event for every send (`MUTLUCELL_LOGGING`). Message texts and the
    /// password are never logged.
    pub logging: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            originator: None,
            charset: Charset::Turkish,
            append_unsubscribe_link: false,
            brand_code: None,
            api_url: DEFAULT_API_URL.to_owned(),
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
            proxy: None,
            logging: false,
        }
    }
}

impl ClientConfig {
    /// Settings with credentials and defaults for everything else.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            ..Self::default()
        }
    }

    /// Set the default originator.
    #[must_use]
    pub fn originator(mut self, originator: impl Into<String>) -> Self {
        self.originator = Some(originator.into());
        self
    }

    /// Set the default charset.
    #[must_use]
    pub fn charset(mut self, charset: Charset) -> Self {
        self.charset = charset;
        self
    }

    /// Set the API base URL.
    #[must_use]
    pub fn api_url(mut self, url: impl Into<String>) -> Self {
        self.api_url = url.into();
        self
    }
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field("username", &self.username)
            .field(
                "password",
                &if self.password.is_empty() {
                    "<unset>"
                } else {
                    "<redacted>"
                },
            )
            .field("originator", &self.originator)
            .field("charset", &self.charset)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

/// Mutlucell's answer to a send request.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SendReceipt {
    /// The package id, used to read the report or to cancel a scheduled send.
    pub id: String,
    /// The credit spent, when Mutlucell reported it.
    pub credits: Option<f64>,
    /// How many `mesaj` entries (texts) were submitted.
    pub messages: usize,
    /// How many recipient numbers were submitted.
    pub recipients: usize,
}

/// The remaining credit of the account.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Balance {
    /// Remaining credits (kontor).
    pub credits: f64,
}

/// The delivery state of one number in a package report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeliveryStatus {
    /// The number as Mutlucell reports it (`905XXXXXXXXX`).
    pub number: String,
    /// The numeric state code, see [`messages::delivery_status`].
    pub code: u16,
}

impl DeliveryStatus {
    /// English description of the state, when it is documented.
    #[must_use]
    pub fn description(&self) -> Option<&'static str> {
        messages::delivery_status(self.code).map(|known| known.en)
    }

    /// Turkish description of the state, when it is documented.
    #[must_use]
    pub fn description_tr(&self) -> Option<&'static str> {
        messages::delivery_status(self.code).map(|known| known.tr)
    }

    /// State `3`: the message reached the phone.
    #[must_use]
    pub fn is_delivered(&self) -> bool {
        self.code == 3
    }
}

/// The result of a blacklist change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BlacklistResult {
    /// How many numbers were added or removed (duplicates count once).
    pub count: u64,
}

/// An async client for the Mutlucell XML SMS gateway.
///
/// Cloning is cheap and shares the connection pool.
#[derive(Clone)]
pub struct MutlucellClient {
    config: ClientConfig,
    client: reqwest::Client,
}

impl fmt::Debug for MutlucellClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MutlucellClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl MutlucellClient {
    /// Build a client from the given settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built, for example because the proxy URL
    /// is invalid.
    pub fn new(mut config: ClientConfig) -> Result<Self> {
        install_tls_provider();

        config.api_url = config.api_url.trim_end_matches('/').to_owned();

        let mut builder = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout);

        if let Some(proxy) = config.proxy.as_deref().filter(|proxy| !proxy.is_empty()) {
            let proxy = reqwest::Proxy::all(proxy).map_err(|error| Error::Config(error.without_url().to_string()))?;
            builder = builder.proxy(proxy);
        }

        let client = builder
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { config, client })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Send one message to one number.
    ///
    /// # Errors
    ///
    /// [`Error::Phone`] for an invalid number, [`ChannelError`] for missing credentials, an
    /// invalid originator or missing text, [`Error::Api`] when Mutlucell refuses, [`Error::Http`]
    /// when it cannot be reached.
    pub async fn send(&self, number: &str, message: impl Into<MutlucellMessage>) -> Result<SendReceipt> {
        self.send_to_many([number], message).await
    }

    /// Send the same text to many numbers in one `mesaj` element (1:n).
    ///
    /// # Errors
    ///
    /// See [`send`](Self::send). Any invalid number fails the whole call before Mutlucell is
    /// contacted; an empty list is [`ChannelError::NothingToSend`].
    pub async fn send_to_many<I, N>(&self, numbers: I, message: impl Into<MutlucellMessage>) -> Result<SendReceipt>
    where
        I: IntoIterator<Item = N>,
        N: AsRef<str>,
    {
        let message = message.into();
        let text = message
            .get_text()
            .filter(|text| !text.is_empty())
            .ok_or(ChannelError::EmptyMessage)?;
        let numbers = parse_numbers(numbers)?;

        if numbers.is_empty() {
            return Err(ChannelError::NothingToSend.into());
        }

        let recipients = numbers.len();

        self.submit(vec![mesaj(text, &numbers)], 1, recipients, message.options())
            .await
    }

    /// Send a different text to each number in one request (n:n): one `mesaj` element per pair.
    ///
    /// # Errors
    ///
    /// [`ChannelError::NothingToSend`] for an empty list, otherwise see [`send`](Self::send).
    pub async fn send_bulk<I, N, T>(&self, messages: I, options: &SendOptions) -> Result<SendReceipt>
    where
        I: IntoIterator<Item = (N, T)>,
        N: AsRef<str>,
        T: AsRef<str>,
    {
        let mut nodes = Vec::new();

        for (number, text) in messages {
            if text.as_ref().is_empty() {
                return Err(ChannelError::EmptyMessage.into());
            }

            nodes.push(mesaj(text.as_ref(), &[PhoneNumber::parse(number.as_ref())?]));
        }

        if nodes.is_empty() {
            return Err(ChannelError::NothingToSend.into());
        }

        let count = nodes.len();

        self.submit(nodes, count, count, options).await
    }

    /// Resolve the recipient and send, the way the notification channel does.
    ///
    /// The number is the message's own [`to`](MutlucellMessage::to) override, else `route`.
    ///
    /// # Errors
    ///
    /// [`ChannelError::MissingRecipient`] when neither is set, otherwise see [`send`](Self::send).
    pub async fn deliver(&self, route: Option<&str>, message: MutlucellMessage) -> Result<SendReceipt> {
        let number = message
            .get_to()
            .filter(|number| !number.trim().is_empty())
            .or_else(|| route.filter(|number| !number.trim().is_empty()))
            .ok_or(ChannelError::MissingRecipient)?
            .to_owned();

        self.send(&number, message).await
    }

    async fn submit(
        &self,
        nodes: Vec<Node>,
        messages: usize,
        recipients: usize,
        options: &SendOptions,
    ) -> Result<SendReceipt> {
        self.ensure_credentials()?;

        let mut attributes = self.credentials();
        let originator = self.resolve_originator(options)?;

        if let Some(originator) = &originator {
            attributes.push(("org", originator.clone()));
        }

        if let Some(charset) = options.charset.unwrap_or(self.config.charset).attribute() {
            attributes.push(("charset", charset.to_owned()));
        }

        if let Some(at) = options.start_at {
            attributes.push(("tarih", format_date(at)));
        }

        if let Some(at) = options.stop_at {
            attributes.push(("bitis", format_date(at)));
        }

        if options
            .append_unsubscribe_link
            .unwrap_or(self.config.append_unsubscribe_link)
        {
            attributes.push(("addLinkToEnd", "true".to_owned()));
        }

        if let Some(code) = options
            .brand_code
            .as_ref()
            .or(self.config.brand_code.as_ref())
            .map(|code| code.trim())
            .filter(|code| !code.is_empty())
        {
            attributes.push(("brandCode", code.to_owned()));
        }

        if self.config.logging {
            tracing::debug!(
                originator = originator.as_deref().unwrap_or(""),
                messages,
                recipients,
                "[LaravelMutlucell] Sending SMS"
            );
        }

        let xml = xml::document("smspack", &attributes, &nodes)?;

        if xml.len() > MAX_XML_BYTES {
            return Err(ChannelError::PayloadTooLarge.into());
        }

        let (status, body) = self.post(SEND, xml).await?;
        let answer = success(status, &body)?;
        let (id, credits) = match answer.split_once('#') {
            Some((id, credits)) => (id.trim(), parse_number(credits)),
            None => (answer.trim(), None),
        };

        if id.is_empty() || !id.chars().all(|character| character.is_ascii_alphanumeric()) {
            return Err(Error::Response(shorten(&body)));
        }

        Ok(SendReceipt {
            id: id.to_owned(),
            credits,
            messages,
            recipients,
        })
    }

    /// Cancel a scheduled package by the id of its [`SendReceipt`]; returns the refunded credit.
    ///
    /// # Errors
    ///
    /// [`Error::Api`] with code `27` when the cancellation fails.
    pub async fn cancel(&self, id: &str) -> Result<f64> {
        let xml = self.request("smsiptal", vec![("id", id.to_owned())], &[])?;
        let (status, body) = self.post(CANCEL, xml).await?;

        number_after_dollar(status, &body)
    }

    /// Query the remaining credit.
    ///
    /// # Errors
    ///
    /// [`Error::Api`] when Mutlucell answers with an error code, for example `23`.
    pub async fn balance(&self) -> Result<Balance> {
        let xml = self.request("smskredi", Vec::new(), &[])?;
        let (status, body) = self.post(BALANCE, xml).await?;

        Ok(Balance {
            credits: number_after_dollar(status, &body)?,
        })
    }

    /// List the originators (sender names) of the account.
    ///
    /// # Errors
    ///
    /// See [`balance`](Self::balance).
    pub async fn originators(&self) -> Result<Vec<String>> {
        let xml = self.request("smsorig", Vec::new(), &[])?;
        let (status, body) = self.post(ORIGINATORS, xml).await?;

        Ok(listing(status, &body)?.split_whitespace().map(str::to_owned).collect())
    }

    /// The delivery report of a package: one [`DeliveryStatus`] per number.
    ///
    /// Mutlucell asks to wait one minute after sending and to poll at most every 15 minutes,
    /// otherwise the account may be blocked.
    ///
    /// # Errors
    ///
    /// See [`balance`](Self::balance).
    pub async fn report(&self, id: &str) -> Result<Vec<DeliveryStatus>> {
        let xml = self.request("smsrapor", vec![("id", id.to_owned())], &[])?;
        let (status, body) = self.post(REPORT, xml).await?;

        Ok(listing(status, &body)?
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let number = parts.next()?;
                let code = parts.next()?.parse().ok()?;

                Some(DeliveryStatus {
                    number: number.to_owned(),
                    code,
                })
            })
            .collect())
    }

    /// The blacklisted numbers (ten digits each).
    ///
    /// # Errors
    ///
    /// See [`balance`](Self::balance).
    pub async fn blacklist(&self) -> Result<Vec<String>> {
        let xml = self.request("blacklist", Vec::new(), &[])?;
        let (status, body) = self.post(BLACKLIST, xml).await?;

        Ok(listing(status, &body)?.split_whitespace().map(str::to_owned).collect())
    }

    /// Block SMS to these numbers.
    ///
    /// # Errors
    ///
    /// [`Error::Phone`] for an invalid number, [`ChannelError::NothingToSend`] for an empty list,
    /// otherwise see [`balance`](Self::balance).
    pub async fn add_to_blacklist<I, N>(&self, numbers: I) -> Result<BlacklistResult>
    where
        I: IntoIterator<Item = N>,
        N: AsRef<str>,
    {
        self.change_blacklist("addblacklist", BLACKLIST_ADD, numbers).await
    }

    /// Allow SMS to these numbers again.
    ///
    /// # Errors
    ///
    /// See [`add_to_blacklist`](Self::add_to_blacklist).
    pub async fn remove_from_blacklist<I, N>(&self, numbers: I) -> Result<BlacklistResult>
    where
        I: IntoIterator<Item = N>,
        N: AsRef<str>,
    {
        self.change_blacklist("dltblacklist", BLACKLIST_DELETE, numbers).await
    }

    /// Empty the whole blacklist (`isAll`). The official example for this call is not well-formed
    /// XML, so the request follows its evident intent; see the README's verification status.
    ///
    /// # Errors
    ///
    /// See [`balance`](Self::balance).
    pub async fn clear_blacklist(&self) -> Result<BlacklistResult> {
        let xml = self.request("dltblacklist", Vec::new(), &[Node::Text("isAll", "true".to_owned())])?;
        let (status, body) = self.post(BLACKLIST_DELETE, xml).await?;

        blacklist_count(status, &body)
    }

    async fn change_blacklist<I, N>(&self, root: &'static str, path: &str, numbers: I) -> Result<BlacklistResult>
    where
        I: IntoIterator<Item = N>,
        N: AsRef<str>,
    {
        let numbers = parse_numbers(numbers)?;

        if numbers.is_empty() {
            return Err(ChannelError::NothingToSend.into());
        }

        let xml = self.request(root, Vec::new(), &[Node::Text("nums", join_numbers(&numbers))])?;
        let (status, body) = self.post(path, xml).await?;

        blacklist_count(status, &body)
    }

    fn ensure_credentials(&self) -> Result<()> {
        if self.config.username.is_empty() || self.config.password.is_empty() {
            return Err(ChannelError::MissingCredentials.into());
        }

        Ok(())
    }

    fn credentials(&self) -> Vec<(&'static str, String)> {
        vec![
            ("ka", self.config.username.clone()),
            ("pwd", self.config.password.clone()),
        ]
    }

    /// A non-send request: credentials plus the given attributes and children.
    fn request(
        &self,
        root: &'static str,
        attributes: Vec<(&'static str, String)>,
        children: &[Node],
    ) -> Result<String> {
        self.ensure_credentials()?;

        let mut all = self.credentials();

        all.extend(attributes);

        xml::document(root, &all, children)
    }

    fn resolve_originator(&self, options: &SendOptions) -> Result<Option<String>> {
        let Some(originator) = options
            .originator
            .as_deref()
            .or(self.config.originator.as_deref())
            .map(str::trim)
            .filter(|originator| !originator.is_empty())
        else {
            return Ok(None);
        };

        if originator.chars().count() > 11 || !originator.is_ascii() {
            return Err(ChannelError::InvalidOriginator(originator.to_owned()).into());
        }

        Ok(Some(originator.to_owned()))
    }

    async fn post(&self, path: &str, xml: String) -> Result<(u16, String)> {
        let response = self
            .client
            .post(format!("{}{path}", self.config.api_url))
            .header("Content-Type", "text/xml; charset=UTF-8")
            .body(xml)
            .send()
            .await?;
        let status = response.status().as_u16();
        let body = response.text().await?;

        Ok((status, body))
    }
}

fn mesaj(text: &str, numbers: &[PhoneNumber]) -> Node {
    Node::Group(
        "mesaj",
        vec![
            Node::Text("metin", text.to_owned()),
            Node::Text("nums", join_numbers(numbers)),
        ],
    )
}

fn join_numbers(numbers: &[PhoneNumber]) -> String {
    numbers
        .iter()
        .map(PhoneNumber::international)
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_numbers<I, N>(numbers: I) -> Result<Vec<PhoneNumber>>
where
    I: IntoIterator<Item = N>,
    N: AsRef<str>,
{
    numbers
        .into_iter()
        .map(|number| PhoneNumber::parse(number.as_ref()).map_err(Error::from))
        .collect()
}

/// `yyyy-MM-dd HH:mm`, the format of `tarih` and `bitis`.
fn format_date(at: DateTime) -> String {
    at.strftime("%Y-%m-%d %H:%M").to_string()
}

fn shorten(body: &str) -> String {
    body.trim().chars().take(64).collect()
}

/// The error for an answer that is not a success.
fn api_error(status: u16, body: &str) -> Error {
    let body = body.trim();
    let code = if !body.is_empty() && body.len() <= 3 && body.chars().all(|character| character.is_ascii_digit()) {
        body.to_owned()
    } else {
        format!("http_{status}")
    };

    ApiError::new(code).with_http_status(status).into()
}

/// The text after the `$` of a success answer, or the error the answer is.
fn success(status: u16, body: &str) -> Result<&str> {
    body.trim().strip_prefix('$').ok_or_else(|| api_error(status, body))
}

/// A list answer (originators, blacklist, report): plain text, or a bare error code.
fn listing(status: u16, body: &str) -> Result<&str> {
    let body = body.trim();

    if !(200..300).contains(&status)
        || (!body.is_empty() && body.len() <= 2 && body.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(api_error(status, body));
    }

    Ok(body)
}

fn parse_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

fn number_after_dollar(status: u16, body: &str) -> Result<f64> {
    parse_number(success(status, body)?).ok_or_else(|| Error::Response(shorten(body)))
}

fn blacklist_count(status: u16, body: &str) -> Result<BlacklistResult> {
    success(status, body)?
        .trim()
        .parse()
        .map(|count| BlacklistResult { count })
        .map_err(|_| Error::Response(shorten(body)))
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one, so
    // install ring unless the application already chose a provider.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_use_the_mutlucell_format_without_seconds() {
        assert_eq!(
            format_date(jiff::civil::date(2026, 12, 4).at(9, 5, 33, 0)),
            "2026-12-04 09:05"
        );
    }

    #[test]
    fn success_answers_are_parsed() {
        assert_eq!(success(200, " $34672#13.0\n").ok(), Some("34672#13.0"));
        assert_eq!(number_after_dollar(200, "$1250.5").ok(), Some(1250.5));
        assert_eq!(blacklist_count(200, "$346").ok(), Some(BlacklistResult { count: 346 }));
    }

    #[test]
    fn bare_codes_and_garbage_become_api_errors() {
        let Err(Error::Api(error)) = success(200, "23") else {
            panic!("expected an API error");
        };

        assert_eq!(error.code(), "23");

        let Err(Error::Api(error)) = success(502, "<html>bad gateway</html>") else {
            panic!("expected an API error");
        };

        assert_eq!(error.code(), "http_502");
    }

    #[test]
    fn list_answers_distinguish_error_codes_from_data() {
        assert!(listing(200, "23").is_err());
        assert_eq!(listing(200, "MUTLUCELL\tDENEME").ok(), Some("MUTLUCELL\tDENEME"));
        assert_eq!(
            listing(200, "5334445566\n5334445567").ok(),
            Some("5334445566\n5334445567")
        );
        assert_eq!(listing(200, "").ok(), Some(""));
    }

    #[test]
    fn the_password_is_not_in_debug_output() {
        let config = ClientConfig::new("user", "s3cret-password");

        assert!(!format!("{config:?}").contains("s3cret-password"));
    }

    #[test]
    fn originators_are_validated_locally() {
        let client = MutlucellClient::new(ClientConfig::new("u", "p")).unwrap_or_else(|_| unreachable!());
        let long = SendOptions::new().originator("TWELVECHARS1");
        let turkish = SendOptions::new().originator("ŞİRKET");
        let fine = SendOptions::new().originator("  MYBRAND ");

        assert!(client.resolve_originator(&long).is_err());
        assert!(client.resolve_originator(&turkish).is_err());
        assert_eq!(
            client.resolve_originator(&fine).ok().flatten().as_deref(),
            Some("MYBRAND")
        );
        assert_eq!(client.resolve_originator(&SendOptions::new()).ok().flatten(), None);
    }
}
