use std::fmt;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::client::ClientConfig;
use crate::message::Charset;

/// The `mutlucell` configuration section, read from the environment (`config/mutlucell.php`).
///
/// Override single fields in `src/app.rs` with `config.section_mut::<MutlucellConfig>().logging = true`.
#[derive(Clone, Section)]
pub struct MutlucellConfig {
    /// Account username (`auth.username` in the PHP package).
    #[env("MUTLUCELL_USERNAME")]
    pub username: String,
    /// Account password or API key (`auth.password`).
    #[env("MUTLUCELL_PASSWORD")]
    pub password: String,
    /// Default originator, the sender name (`default_sender`). Optional for accounts without one.
    #[env("MUTLUCELL_ORIGINATOR")]
    pub originator: Option<String>,
    /// `turkish` (Turkish characters, default), `default` (converted to English letters) or `unicode`.
    #[env("MUTLUCELL_CHARSET", default = Charset::Turkish)]
    pub charset: Charset,
    /// Append the opt-out link to messages (`append_unsubscribe_link`).
    #[env("MUTLUCELL_APPEND_UNSUBSCRIBE_LINK", default = false)]
    pub append_unsubscribe_link: bool,
    /// IYS brand code for commercial messages.
    #[env("MUTLUCELL_BRAND_CODE")]
    pub brand_code: Option<String>,
    /// API base URL, for proxies and tests.
    #[env("MUTLUCELL_API_URL", default = "https://smsgw.mutlucell.com")]
    pub api_url: String,
    /// Request timeout.
    #[env("MUTLUCELL_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
    /// Connect timeout.
    #[env("MUTLUCELL_CONNECT_TIMEOUT", seconds, default = 10)]
    pub connect_timeout: ExactDuration,
    /// Optional proxy URL.
    #[env("MUTLUCELL_PROXY")]
    pub proxy: Option<String>,
    /// Emit a debug log line for every send (message texts are never logged).
    #[env("MUTLUCELL_LOGGING", default = false)]
    pub logging: bool,
}

impl fmt::Debug for MutlucellConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MutlucellConfig")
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

impl MutlucellConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn client_config(&self) -> ClientConfig {
        let non_empty = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());

        ClientConfig {
            username: self.username.clone(),
            password: self.password.clone(),
            originator: non_empty(&self.originator),
            charset: self.charset,
            append_unsubscribe_link: self.append_unsubscribe_link,
            brand_code: non_empty(&self.brand_code),
            api_url: self.api_url.clone(),
            timeout: self.timeout.into(),
            connect_timeout: self.connect_timeout.into(),
            proxy: non_empty(&self.proxy),
            logging: self.logging,
        }
    }
}
