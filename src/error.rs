//! Typed errors for the Mutlucell client and the notification channel.

use crate::messages;
use crate::phone::PhoneError;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while sending through Mutlucell.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Mutlucell answered with an error code.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The channel or client is not configured correctly, or the input is unusable.
    #[error(transparent)]
    Channel(#[from] ChannelError),
    /// A phone number is not a Turkish mobile number.
    #[error(transparent)]
    Phone(#[from] PhoneError),
    /// The request never produced a Mutlucell answer (connection, timeout, TLS, unreadable body).
    #[error("Mutlucell request failed: {0}")]
    Http(#[source] reqwest::Error),
    /// The HTTP client could not be built, for example because of an invalid proxy URL.
    #[error("Invalid Mutlucell client configuration: {0}")]
    Config(String),
    /// Mutlucell answered successfully but in a shape this crate cannot read.
    #[error("{message}: [{0}]", message = messages::UNEXPECTED_RESPONSE)]
    Response(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}

impl Error {
    /// The Mutlucell error code when this is an [`ApiError`].
    #[must_use]
    pub fn mutlucell_code(&self) -> Option<&str> {
        match self {
            Self::Api(error) => Some(error.code()),
            _ => None,
        }
    }
}

/// An error code answered by Mutlucell.
///
/// Mutlucell answers errors as a bare number (for example `23`) instead of the `$...` success
/// form. Anything else that is not a success, such as an HTML error page from a proxy, becomes an
/// error whose code is `http_<status>` or the (shortened) body.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Mutlucell API Error [{code}]: {}", self.message())]
pub struct ApiError {
    code: String,
    http_status: Option<u16>,
}

impl ApiError {
    /// Create an error from a response code.
    #[must_use]
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            http_status: None,
        }
    }

    /// Attach the HTTP status of the response.
    #[must_use]
    pub fn with_http_status(mut self, status: u16) -> Self {
        self.http_status = Some(status);
        self
    }

    /// The Mutlucell error code, for example `"23"`.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The HTTP status of the response, when known.
    #[must_use]
    pub fn http_status(&self) -> Option<u16> {
        self.http_status
    }

    /// A readable English message for the documented code.
    #[must_use]
    pub fn message(&self) -> &str {
        messages::describe(&self.code)
            .map(|known| known.en)
            .unwrap_or(messages::UNKNOWN_API_ERROR)
    }

    /// A readable Turkish message for the documented code.
    #[must_use]
    pub fn message_tr(&self) -> &str {
        messages::describe(&self.code)
            .map(|known| known.tr)
            .unwrap_or(messages::tr::UNKNOWN_API_ERROR)
    }

    /// Codes `23`, `30` and `34`: wrong credentials, inactive account or no API access.
    #[must_use]
    pub fn is_auth_error(&self) -> bool {
        matches!(self.code.as_str(), "23" | "30" | "34")
    }

    /// Code `21`: the account does not own the originator.
    #[must_use]
    pub fn is_invalid_originator(&self) -> bool {
        self.code == "21"
    }

    /// Code `22`: the credit is not enough.
    #[must_use]
    pub fn is_insufficient_credit(&self) -> bool {
        self.code == "22"
    }

    /// Codes `24` and `25`: another operation is active or the SMSC is stopped; retry shortly.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        matches!(self.code.as_str(), "24" | "25")
    }
}

/// A configuration or input error raised before Mutlucell is called.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChannelError {
    /// The notifiable type cannot receive Mutlucell notifications.
    #[error("Notifiable [{0}] does not implement Receives<Mutlucell>.")]
    InvalidNotifiable(String),
    /// `MUTLUCELL_USERNAME` or `MUTLUCELL_PASSWORD` is empty.
    #[error("{}", messages::MISSING_CREDENTIALS)]
    MissingCredentials,
    /// No recipient on the message or from the notifiable.
    #[error("{}", messages::MISSING_RECIPIENT)]
    MissingRecipient,
    /// The message has no text.
    #[error("{}", messages::EMPTY_MESSAGE)]
    EmptyMessage,
    /// A send was given no recipients or messages.
    #[error("{}", messages::NO_MESSAGES)]
    NothingToSend,
    /// The originator is longer than 11 characters or not ASCII.
    #[error("{message} Got [{0}].", message = messages::INVALID_ORIGINATOR)]
    InvalidOriginator(String),
    /// The XML request would exceed the documented 8 MB limit.
    #[error("{}", messages::PAYLOAD_TOO_LARGE)]
    PayloadTooLarge,
}

impl ChannelError {
    /// The Turkish version of this error's message.
    #[must_use]
    pub fn message_tr(&self) -> String {
        match self {
            Self::InvalidNotifiable(name) => format!("Alıcı [{name}] Receives<Mutlucell> uygulamıyor."),
            Self::MissingCredentials => messages::tr::MISSING_CREDENTIALS.to_owned(),
            Self::MissingRecipient => messages::tr::MISSING_RECIPIENT.to_owned(),
            Self::EmptyMessage => messages::tr::EMPTY_MESSAGE.to_owned(),
            Self::NothingToSend => messages::tr::NO_MESSAGES.to_owned(),
            Self::InvalidOriginator(value) => format!("{} Verilen [{value}].", messages::tr::INVALID_ORIGINATOR),
            Self::PayloadTooLarge => messages::tr::PAYLOAD_TOO_LARGE.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_codes_have_readable_english_and_turkish_messages() {
        let error = ApiError::new("23");

        assert!(error.message().contains("password"));
        assert!(error.message_tr().contains("parolanız"));
        assert!(error.is_auth_error());
        assert_eq!(
            error.to_string(),
            format!("Mutlucell API Error [23]: {}", error.message())
        );
    }

    #[test]
    fn every_documented_code_is_described_in_both_languages() {
        for code in ["20", "21", "22", "23", "24", "25", "27", "30", "34"] {
            let known = messages::describe(code);

            assert!(
                known.is_some_and(|known| !known.en.is_empty() && !known.tr.is_empty()),
                "{code}"
            );
        }
    }

    #[test]
    fn unknown_codes_fall_back_to_a_generic_message() {
        let error = ApiError::new("999");

        assert_eq!(error.message(), messages::UNKNOWN_API_ERROR);
        assert_eq!(error.message_tr(), messages::tr::UNKNOWN_API_ERROR);
    }

    #[test]
    fn predicates_follow_the_documented_codes() {
        assert!(ApiError::new("21").is_invalid_originator());
        assert!(ApiError::new("22").is_insufficient_credit());
        assert!(ApiError::new("24").is_retryable());
        assert!(ApiError::new("25").is_retryable());
        assert!(!ApiError::new("22").is_auth_error());
    }

    #[test]
    fn delivery_states_are_described() {
        assert_eq!(messages::delivery_status(3).map(|known| known.en), Some("Delivered"));
        assert_eq!(messages::delivery_status(21).map(|known| known.tr), Some("Kara liste"));
        assert!(messages::delivery_status(99).is_none());
    }
}
