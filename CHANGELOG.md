# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-02

First release: Mutlucell SMS for Laravel Rust, the Rust counterpart of the PHP package `ardakilic/mutlucell`.

### Added

- `MutlucellClient`, an async client for the Mutlucell XML SMS gateway: `send` (one number), `send_to_many` (one text,
  many numbers), `send_bulk` (a different text per number in one package), scheduled send (`tarih`) and retry end time
  (`bitis`), `cancel`, `balance`, `originators`, `report` (delivery state per number) and the blacklist calls
  (`blacklist`, `add_to_blacklist`, `remove_from_blacklist`, `clear_blacklist`), with timeouts, proxy support and a
  configurable API base URL.
- Requests are built with `quick-xml`, so message text and attribute values are always escaped; characters XML cannot
  represent are dropped and requests over the documented 8 MB limit are refused locally.
- Turkish character support through `charset="turkish"` (default), plus `default` and `unicode`.
- `PhoneNumber` / `normalize_phone`: `0532...`, `+90532...`, `0090532...`, `90532...` and `532...` all become the
  same number; invalid numbers fail before any request.
- Typed errors: `ApiError` with the documented Mutlucell error codes mapped to English and Turkish messages
  (`message()`, `message_tr()`), and `ChannelError` for configuration and input problems.
- `laravel` feature (default): `MutlucellConfig` section (`MUTLUCELL_*` variables), `MutlucellServiceProvider` (client
  singleton), the `mutlucell` notification channel and the `mutlucell:test` command.
