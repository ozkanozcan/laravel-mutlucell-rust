# laravel-mutlucell

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

[Mutlucell](https://www.mutlucell.com.tr) SMS notifications for [Laravel Rust](https://laravel.com/rust), with a
standalone client for Mutlucell's XML SMS gateway that you can use without the framework. Rust counterpart of the PHP
package [ardakilic/mutlucell](https://github.com/Ardakilic/laravel-mutlucell-sms). This is an independent community
package and is not affiliated with Mutlucell.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is pre-1.0 and its API may change. All framework code in this
> crate lives in the `integration` module behind the `laravel` feature, so a framework change only touches that
> layer. The client, message builder and phone normalization do not depend on the framework.

## Installation

```shell
cargo add laravel-mutlucell
```

Use only the client, without Laravel Rust:

```shell
cargo add laravel-mutlucell --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_mutlucell::MutlucellServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(MutlucellServiceProvider);
})
```

The provider registers the `mutlucell` config section, a `MutlucellClient` singleton, the `mutlucell` notification
channel and the `mutlucell:test` command.

## Configuration

Put the settings in `.env`. The names follow the keys of the PHP package's `config/mutlucell.php`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `MUTLUCELL_USERNAME` | empty | Account username (`ka`). |
| `MUTLUCELL_PASSWORD` | empty | Account password, or the API key if you created one (`pwd`). Never logged, redacted from `Debug`. |
| `MUTLUCELL_ORIGINATOR` | none | Default originator, the sender name (`org`). Optional; the PHP package calls it `default_sender`. |
| `MUTLUCELL_CHARSET` | `turkish` | `turkish` keeps Turkish characters; `default` converts them to English letters; `unicode` for other scripts. |
| `MUTLUCELL_APPEND_UNSUBSCRIBE_LINK` | `false` | Append Mutlucell's opt-out link (`addLinkToEnd`). |
| `MUTLUCELL_BRAND_CODE` | none | IYS brand code for commercial messages (`brandCode`). |
| `MUTLUCELL_API_URL` | `https://smsgw.mutlucell.com` | API base URL, for proxies and tests. |
| `MUTLUCELL_TIMEOUT` | `30` | Request timeout in seconds. |
| `MUTLUCELL_CONNECT_TIMEOUT` | `10` | Connect timeout in seconds. |
| `MUTLUCELL_PROXY` | none | Proxy URL. |
| `MUTLUCELL_LOGGING` | `false` | Debug log line per send (message texts and the password are never logged). |

The PHP package's own `queue` option has no counterpart here: queue the notification with the framework instead.
An originator is at most 11 characters and has no Turkish characters; this is checked before a request is made.

## Notifications

```rust
use laravel::notification::{self, Receives};
use laravel_mutlucell::{Mutlucell, MutlucellMessage};

impl Receives<Mutlucell> for User {
    fn route(&self) -> Option<String> {
        self.phone.clone() // 0532 123 45 67, +90 532 123 45 67, 532... all work
    }
}

struct OrderShipped { number: String }

#[notification]
impl OrderShipped {
    #[via(Mutlucell)]
    fn mutlucell(&self, _user: &User) -> MutlucellMessage {
        MutlucellMessage::create(format!("{} numaralı siparişiniz yola çıktı.", self.number))
            // .originator("OTHERBRAND")
            // .start_at(jiff::civil::date(2026, 12, 24).at(9, 30, 0, 0))
    }
}

notification::to(&user).send(OrderShipped { number: "A-1042".into() }).await?;
```

A message's own `.to(..)` wins over the notifiable's route. Return `None` from `route` to skip SMS for that user.

## Plain Rust

```rust
use laravel_mutlucell::{ClientConfig, MutlucellClient, SendOptions};

let client = MutlucellClient::new(ClientConfig::new("username", "password").originator("MYBRAND"))?;

// One text, one or many numbers.
let receipt = client.send("0532 123 45 67", "Merhaba").await?;
client.send_to_many(["05321234567", "+905441234567"], "Kampanya başladı").await?;

// A different text per number, in one package.
client.send_bulk([("5321234567", "Ayşe, 10 TL"), ("5441234567", "Mehmet, 20 TL")], &SendOptions::new()).await?;

// Credit, originators, delivery report, cancelling a scheduled package.
let balance = client.balance().await?;
let originators = client.originators().await?;
let report = client.report(&receipt.id).await?;
let refunded = client.cancel(&receipt.id).await?;

// Blacklist.
client.add_to_blacklist(["05321234567"]).await?;
```

`mutlucell:test` queries the credit and the originators and, with `--to=05XXXXXXXXX`, sends a test SMS.

Turkish characters: the client sends `charset="turkish"` by default, so ç, ğ, ı, ö, ş and ü arrive intact (one SMS
holds 150 characters instead of 155; the characters Ş, ş, Ğ, ğ, ç, ı and İ count double). With `default`, Mutlucell
converts them to English letters.

## Errors

`laravel_mutlucell::Error` separates `ApiError` (Mutlucell answered with a code), `ChannelError` (missing credentials
or recipient, empty text, invalid originator, oversized request), `PhoneError` (not a Turkish mobile number), a
`Response` error for success answers this crate cannot read, and transport errors. The documented codes map to
readable messages: `error.message()` in English, `error.message_tr()` in Turkish, `error.code()` for the raw code.
The Turkish strings are also constants in `laravel_mutlucell::messages::tr`. Delivery report states have the same
treatment through `DeliveryStatus::description()` and `description_tr()`.

## Feature flags

- `laravel` (default): config section, service provider, `mutlucell` channel and `mutlucell:test`.

## Testing

Tests never call Mutlucell; they use a local mock server that asserts the exact XML. Use
`laravel::notification::fake()` in your own tests to assert on `MutlucellMessage`s without sending.

## Verification status

Implemented from Mutlucell's official XML API documentation, which is public:

- <https://www.mutlucell.com.tr/api> (index) and <https://www.mutlucell.com.tr/toplusmsapi/> (the "MUTLUCELL-API"
  manual; pages `hm_xml_kodunu_post_etme`, `hm_smspack_parametreleri`, `hm_hata_kodlari`, `hm_paket_raporu`,
  `hm_kontr_sorgulama`, `hm_originatr_sorgulama`, `hm_ileri_tarihli_mesaji_iptal_etm` and the `hm_kara_liste_*`
  pages).
- Endpoints (all `POST`, `Content-Type: text/xml; charset=UTF-8`, credentials as `ka` and `pwd` attributes):
  `https://smsgw.mutlucell.com/smsgw-ws/` plus `sndblkex` (send), `cnclblkex` (cancel), `gtcrdtex` (credit),
  `gtorgex` (originators), `gtblkrprtex` (package report), `addblklst`, `dltblklst`, `gtblklst` (blacklist).
- Answers: `$<id>#<credits>` for a send, `$<credits>` for credit and cancel, `$<count>` for blacklist changes, a bare
  number for errors (`20`, `21`, `22`, `23`, `24`, `25`, `27`, `30`, `34`).

Not confirmed, treat with care:

- Documented but not exercised against a live account: no test here talks to Mutlucell.
- The time zone of `tarih` and `bitis` (assumed Turkey local time) and that seconds are ignored; the docs show
  `yyyy-MM-dd HH:mm` only.
- The success answer of the package report and of the originator and blacklist lists is plain text whose exact shape
  comes from the documentation's examples. A bare one- or two-digit answer is treated as an error code, anything else
  as data.
- The official example for deleting the whole blacklist (`isAll`) is not well-formed XML; `clear_blacklist` sends
  `<dltblacklist ...><isAll>true</isAll></dltblacklist>`, the evident intent.
- Numbers are sent in the international `905XXXXXXXXX` form (the docs say any format is accepted).
- Not implemented: the inbound SMS, delivery summary (`gtsummaryex`) and per-number report (`srchblkrprtapi`)
  endpoints.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-mutlucell-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE).

---

# Türkçe

[Mutlucell](https://www.mutlucell.com.tr) SMS bildirimleri, [Laravel Rust](https://laravel.com/rust) için. Çerçeveden
bağımsız çalışan bir XML SMS istemcisi de içerir. PHP tarafındaki
[ardakilic/mutlucell](https://github.com/Ardakilic/laravel-mutlucell-sms) paketinin Rust karşılığıdır; Mutlucell ile
bir bağı yoktur. Laravel Rust henüz beta aşamasındadır.

## Kurulum

```shell
cargo add laravel-mutlucell
```

`src/app.rs` içinde provider'ı ekleyin:

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_mutlucell::MutlucellServiceProvider);
})
```

`.env` dosyasına ayarları yazın:

```
MUTLUCELL_USERNAME=kullaniciadi
MUTLUCELL_PASSWORD=sifreniz
MUTLUCELL_ORIGINATOR=MARKANIZ
```

## Kullanım

`Receives<Mutlucell>` ile alıcının telefonunu verin (`0532...`, `+90532...`, `532...` biçimlerinin hepsi kabul
edilir) ve `#[via(Mutlucell)]` ile `MutlucellMessage` döndürün. Türkçe karakterler varsayılan olarak
`charset="turkish"` ile korunur. İleri tarihli gönderim için `.start_at(..)`, farklı originatör için
`.originator(..)` kullanın. Tek istekte tek metin birden çok numaraya (`send_to_many`) ya da her numaraya ayrı metin
(`send_bulk`) gönderilebilir; kontör için `balance`, originatörler için `originators`, rapor için `report`, ileri
tarihli paketi iptal için `cancel` vardır.

Hatalar Mutlucell'in belgelenmiş kodlarına göre okunabilir mesajlara çevrilir: `error.message()` İngilizce,
`error.message_tr()` Türkçe döner. Yapılandırmanızı denemek için `mutlucell:test --to=05XXXXXXXXX` komutunu
çalıştırın. Hangi kısımların resmi belgelerden alındığı ve hangilerinin doğrulanmadığı yukarıdaki "Verification
status" bölümünde listelenmiştir.
