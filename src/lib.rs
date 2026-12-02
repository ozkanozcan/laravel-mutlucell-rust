//! Mutlucell SMS notifications for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`MutlucellClient`], [`MutlucellMessage`], [`PhoneNumber`], [`Error`]) does not
//!   depend on any framework and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`MutlucellServiceProvider`], the `mutlucell` notification channel and the
//!   `mutlucell:test` command.
//!
//! The password is never logged, and message texts are never logged.

mod client;
mod error;
mod message;
pub mod messages;
mod phone;
mod xml;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{
    Balance, BlacklistResult, ClientConfig, DEFAULT_API_URL, DeliveryStatus, MutlucellClient, SendReceipt,
};
pub use error::{ApiError, ChannelError, Error, Result};
pub use message::{Charset, MutlucellMessage, SendOptions, UnknownCharset};
pub use phone::{PhoneError, PhoneNumber, normalize as normalize_phone};

#[cfg(feature = "laravel")]
pub use integration::{Mutlucell, MutlucellConfig, MutlucellServiceProvider};
