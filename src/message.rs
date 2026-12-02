//! The message builder (`MutlucellMessage`) and the small value types it uses.

use std::fmt;
use std::str::FromStr;

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

/// Character set of the message, Mutlucell's `charset` attribute.
///
/// The charset decides how many characters fit in one SMS (and so the price): 155 for
/// [`Default`](Self::Default), 150 for [`Turkish`](Self::Turkish) and 65 for [`Unicode`](Self::Unicode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Charset {
    /// Send `charset="turkish"` so Turkish characters (ç, ğ, ı, ö, ş, ü) arrive intact. This is
    /// the default of this crate.
    #[default]
    Turkish,
    /// Send no `charset`: Mutlucell's default, where Turkish characters are converted to their
    /// English look-alikes (ş becomes s).
    Default,
    /// Send `charset="unicode"` for Russian, Arabic and other scripts.
    Unicode,
}

impl Charset {
    /// The value of the `charset` attribute, or `None` when the attribute is left out.
    #[must_use]
    pub fn attribute(self) -> Option<&'static str> {
        match self {
            Self::Turkish => Some("turkish"),
            Self::Default => None,
            Self::Unicode => Some("unicode"),
        }
    }
}

impl fmt::Display for Charset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Turkish => "turkish",
            Self::Default => "default",
            Self::Unicode => "unicode",
        })
    }
}

/// The value of `MUTLUCELL_CHARSET` was not `default`, `turkish` or `unicode`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown charset [{0}]. Use default, turkish or unicode.")]
pub struct UnknownCharset(pub String);

impl FromStr for Charset {
    type Err = UnknownCharset;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "turkish" | "tr" => Ok(Self::Turkish),
            "default" | "gsm" | "ascii" | "" => Ok(Self::Default),
            "unicode" => Ok(Self::Unicode),
            _ => Err(UnknownCharset(value.to_owned())),
        }
    }
}

/// Options shared by every message of one send request (one `smspack`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendOptions {
    /// Originator (sender name, `org`), overriding `MUTLUCELL_ORIGINATOR`.
    pub originator: Option<String>,
    /// Character set, overriding `MUTLUCELL_CHARSET`.
    pub charset: Option<Charset>,
    /// Scheduled send time (`tarih`), written as `yyyy-MM-dd HH:mm` (no seconds).
    pub start_at: Option<DateTime>,
    /// Time after which undelivered messages stop being retried (`bitis`); the default is 24 hours.
    pub stop_at: Option<DateTime>,
    /// Append the opt-out link (`addLinkToEnd`), overriding `MUTLUCELL_APPEND_UNSUBSCRIBE_LINK`.
    pub append_unsubscribe_link: Option<bool>,
    /// The IYS brand code for commercial messages (`brandCode`), overriding `MUTLUCELL_BRAND_CODE`.
    pub brand_code: Option<String>,
}

impl SendOptions {
    /// Empty options: everything comes from the configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Override the originator.
    #[must_use]
    pub fn originator(mut self, originator: impl Into<String>) -> Self {
        self.originator = Some(originator.into());
        self
    }

    /// Override the charset.
    #[must_use]
    pub fn charset(mut self, charset: Charset) -> Self {
        self.charset = Some(charset);
        self
    }

    /// Send at a later time.
    #[must_use]
    pub fn start_at(mut self, at: DateTime) -> Self {
        self.start_at = Some(at);
        self
    }

    /// Stop retrying undelivered messages after this time.
    #[must_use]
    pub fn stop_at(mut self, at: DateTime) -> Self {
        self.stop_at = Some(at);
        self
    }

    /// Turn the opt-out link on or off for this request.
    #[must_use]
    pub fn append_unsubscribe_link(mut self, append: bool) -> Self {
        self.append_unsubscribe_link = Some(append);
        self
    }

    /// Set the IYS brand code.
    #[must_use]
    pub fn brand_code(mut self, code: impl Into<String>) -> Self {
        self.brand_code = Some(code.into());
        self
    }
}

/// One SMS: text plus optional recipient and [`SendOptions`].
///
/// ```
/// use laravel_mutlucell::MutlucellMessage;
///
/// let message = MutlucellMessage::create("Siparişiniz yola çıktı").originator("MYBRAND");
/// assert_eq!(message.get_text(), Some("Siparişiniz yola çıktı"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutlucellMessage {
    text: Option<String>,
    to: Option<String>,
    options: SendOptions,
}

impl MutlucellMessage {
    /// An empty message (text unset).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A message with the given text.
    #[must_use]
    pub fn create(text: impl Into<String>) -> Self {
        Self::new().text(text)
    }

    /// Set the text.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Send to this number instead of the notifiable's route.
    #[must_use]
    pub fn to(mut self, number: impl Into<String>) -> Self {
        self.to = Some(number.into());
        self
    }

    /// Override the originator (sender name).
    #[must_use]
    pub fn originator(mut self, originator: impl Into<String>) -> Self {
        self.options.originator = Some(originator.into());
        self
    }

    /// Override the charset.
    #[must_use]
    pub fn charset(mut self, charset: Charset) -> Self {
        self.options.charset = Some(charset);
        self
    }

    /// Schedule the message.
    #[must_use]
    pub fn start_at(mut self, at: DateTime) -> Self {
        self.options.start_at = Some(at);
        self
    }

    /// Stop retrying undelivered messages after this time.
    #[must_use]
    pub fn stop_at(mut self, at: DateTime) -> Self {
        self.options.stop_at = Some(at);
        self
    }

    /// Turn the opt-out link on or off for this message.
    #[must_use]
    pub fn append_unsubscribe_link(mut self, append: bool) -> Self {
        self.options.append_unsubscribe_link = Some(append);
        self
    }

    /// Set the IYS brand code.
    #[must_use]
    pub fn brand_code(mut self, code: impl Into<String>) -> Self {
        self.options.brand_code = Some(code.into());
        self
    }

    /// The text, when set.
    #[must_use]
    pub fn get_text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The recipient override, when set.
    #[must_use]
    pub fn get_to(&self) -> Option<&str> {
        self.to.as_deref()
    }

    /// The send options.
    #[must_use]
    pub fn options(&self) -> &SendOptions {
        &self.options
    }
}

impl From<&str> for MutlucellMessage {
    fn from(text: &str) -> Self {
        Self::create(text)
    }
}

impl From<String> for MutlucellMessage {
    fn from(text: String) -> Self {
        Self::create(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charset_parses_like_the_env_variable() {
        assert_eq!("turkish".parse(), Ok(Charset::Turkish));
        assert_eq!("TR".parse(), Ok(Charset::Turkish));
        assert_eq!("default".parse(), Ok(Charset::Default));
        assert_eq!("Unicode".parse(), Ok(Charset::Unicode));
        assert!("utf-16".parse::<Charset>().is_err());
    }

    #[test]
    fn the_default_charset_leaves_the_attribute_out() {
        assert_eq!(Charset::Default.attribute(), None);
        assert_eq!(Charset::Turkish.attribute(), Some("turkish"));
        assert_eq!(Charset::Unicode.attribute(), Some("unicode"));
    }

    #[test]
    fn the_builder_sets_everything() {
        let at = jiff::civil::date(2026, 12, 24).at(9, 30, 0, 0);
        let message = MutlucellMessage::create("hi")
            .to("0532 123 45 67")
            .originator("BRAND")
            .charset(Charset::Default)
            .start_at(at)
            .append_unsubscribe_link(true)
            .brand_code("123456");

        assert_eq!(message.get_to(), Some("0532 123 45 67"));
        assert_eq!(message.options().originator.as_deref(), Some("BRAND"));
        assert_eq!(message.options().start_at, Some(at));
        assert_eq!(message.options().append_unsubscribe_link, Some(true));
        assert_eq!(message.options().brand_code.as_deref(), Some("123456"));
    }
}
