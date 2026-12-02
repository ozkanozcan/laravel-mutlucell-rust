//! User-facing strings and the Mutlucell response code tables.
//!
//! Laravel Rust 0.1 has no translation system, so the English set lives at module level and the
//! Turkish set in [`tr`]. [`describe`] maps a documented Mutlucell error code to both and
//! [`delivery_status`] does the same for the delivery report states. Codes come from the official
//! Mutlucell XML API documentation (see the README for the URLs).

/// Missing credentials.
pub const MISSING_CREDENTIALS: &str =
    "Mutlucell credentials are not configured. Set MUTLUCELL_USERNAME and MUTLUCELL_PASSWORD in your .env file.";
/// Missing recipient.
pub const MISSING_RECIPIENT: &str =
    "No Mutlucell recipient. Implement Receives<Mutlucell> on your notifiable or call to() on the message.";
/// Empty message text.
pub const EMPTY_MESSAGE: &str = "A Mutlucell message needs text.";
/// Nothing to send.
pub const NO_MESSAGES: &str = "There is nothing to send: the recipient or message list is empty.";
/// Invalid originator.
pub const INVALID_ORIGINATOR: &str =
    "A Mutlucell originator is at most 11 characters and contains no Turkish or other non-ASCII characters.";
/// The XML request is larger than the documented limit.
pub const PAYLOAD_TOO_LARGE: &str = "The Mutlucell XML request would be larger than the documented 8 MB limit.";
/// The answer could not be understood.
pub const UNEXPECTED_RESPONSE: &str = "Mutlucell sent an answer this crate cannot read";
/// Description used when Mutlucell sends an unknown code.
pub const UNKNOWN_API_ERROR: &str = "Unknown Mutlucell API error";

/// The Turkish (`tr`) strings.
pub mod tr {
    /// Missing credentials.
    pub const MISSING_CREDENTIALS: &str = "Mutlucell kimlik bilgileri yapılandırılmamış. .env dosyanıza MUTLUCELL_USERNAME ve MUTLUCELL_PASSWORD ekleyin.";
    /// Missing recipient.
    pub const MISSING_RECIPIENT: &str =
        "Mutlucell alıcısı yok. Bildirim alıcınızda Receives<Mutlucell> uygulayın veya mesajda to() kullanın.";
    /// Empty message text.
    pub const EMPTY_MESSAGE: &str = "Mutlucell mesajının bir metni olmalı.";
    /// Nothing to send.
    pub const NO_MESSAGES: &str = "Gönderilecek bir şey yok: alıcı veya mesaj listesi boş.";
    /// Invalid originator.
    pub const INVALID_ORIGINATOR: &str =
        "Mutlucell originatörü en fazla 11 karakter olmalı ve Türkçe ya da ASCII dışı karakter içermemeli.";
    /// The XML request is larger than the documented limit.
    pub const PAYLOAD_TOO_LARGE: &str = "Mutlucell XML isteği belgelenen 8 MB sınırından büyük olurdu.";
    /// The answer could not be understood.
    pub const UNEXPECTED_RESPONSE: &str = "Mutlucell bu kütüphanenin okuyamadığı bir yanıt gönderdi";
    /// Description used when Mutlucell sends an unknown code.
    pub const UNKNOWN_API_ERROR: &str = "Bilinmeyen Mutlucell API hatası";
}

/// A response code described in English and Turkish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Description {
    /// English text.
    pub en: &'static str,
    /// Turkish text.
    pub tr: &'static str,
}

const fn d(en: &'static str, tr: &'static str) -> Option<Description> {
    Some(Description { en, tr })
}

/// Describe a Mutlucell error code, or `None` when it is not documented.
///
/// Codes `20`, `21`, `22`, `23`, `24`, `25`, `27`, `30` and `34` are listed in the official
/// documentation (the Turkish text of the English message is the documentation's own wording).
#[must_use]
pub fn describe(code: &str) -> Option<Description> {
    match code {
        "20" => d(
            "The posted XML is missing or malformed (code 20 is also returned when an account without short code activation uses shortCodeKeyword).",
            "Post edilen XML eksik veya hatalı (20 ayrıca kısa kod aktivasyonu olmayan bir hesap shortCodeKeyword kullandığında döner).",
        ),
        "21" => d(
            "You do not own the originator that was used.",
            "Kullanılan originatöre sahip değilsiniz.",
        ),
        "22" => d("Your credit is insufficient.", "Kontörünüz yetersiz."),
        "23" => d(
            "Your username or password is incorrect.",
            "Kullanıcı adı ya da parolanız hatalı.",
        ),
        "24" => d(
            "Another operation of your account is currently active.",
            "Şu anda size ait başka bir işlem aktif.",
        ),
        "25" => d(
            "The SMSC is stopped. Try again in 1-2 minutes.",
            "SMSC durdu. İşlemi 1-2 dakika sonra tekrar deneyin.",
        ),
        "27" => d("The cancellation failed.", "İptal işlemi başarısız."),
        "30" => d("The account has not been activated.", "Hesap aktivasyonu sağlanmamış."),
        "34" => d(
            "Your account is closed to API access.",
            "Hesabınız API erişimine kapalı.",
        ),
        _ => None,
    }
}

/// A delivery report state of one number, from the package report.
///
/// Codes `0` to `22` are listed in the official documentation (some are missing from it).
#[must_use]
pub fn delivery_status(code: u16) -> Option<Description> {
    match code {
        0 => d("Not sent", "Gönderilmedi"),
        1 => d("Processing", "İşleniyor"),
        2 => d("Sent", "Gönderildi"),
        3 => d("Delivered", "Başarılı"),
        4 => d("Pending", "Beklemede"),
        5 => d("Timed out", "Zamanaşımı"),
        6 => d("Failed", "Başarısız"),
        7 => d("Rejected", "Reddedildi"),
        11 => d("Unknown", "Bilinmiyor"),
        12 => d("No network", "Hat yok"),
        13 => d("Error", "Hatalı"),
        15 => d("Unused number", "Kullanılmayan numara"),
        16 => d("Closed to SMS", "SMS almaya kapalı"),
        17 => d("Message memory full", "Mesaj hafızası dolu"),
        18 => d("Roaming", "Roaming"),
        19 => d("Teleservice closed", "Teleservis kapalı"),
        20 => d("Number being ported", "Taşınacak numara"),
        21 => d("Blacklisted", "Kara liste"),
        22 => d("Rejected by IYS", "İYS ret"),
        _ => None,
    }
}
