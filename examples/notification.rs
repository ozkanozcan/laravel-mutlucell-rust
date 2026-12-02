//! Sends an SMS through the `mutlucell` channel.
//!
//! ```shell
//! MUTLUCELL_USERNAME=user MUTLUCELL_PASSWORD=secret MUTLUCELL_ORIGINATOR=MYBRAND cargo run --example notification
//! ```
//!
//! In a real application the provider is registered in `src/app.rs` and notifications are sent
//! from handlers or jobs; this example boots a minimal application and sends one directly.

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_mutlucell::{Mutlucell, MutlucellMessage, MutlucellServiceProvider};

/// A notifiable. Real applications usually implement `Receives<Mutlucell>` on their `User` model.
struct Customer {
    phone: Option<String>,
}

impl Receives<Mutlucell> for Customer {
    fn route(&self) -> Option<String> {
        self.phone.clone()
    }
}

struct OrderShipped {
    number: &'static str,
}

#[notification]
impl OrderShipped {
    #[via(Mutlucell)]
    fn mutlucell(&self, _customer: &Customer) -> MutlucellMessage {
        MutlucellMessage::create(format!("{} numaralı siparişiniz kargoya verildi.", self.number))
    }
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(MutlucellServiceProvider);
        })
        .create();

    // Any Turkish format works: 0532 123 45 67, +90 532 123 45 67, 532 123 45 67.
    let customer = Customer {
        phone: Some("0532 123 45 67".to_owned()),
    };

    app.scope(async || {
        notification::to(&customer)
            .send(OrderShipped { number: "A-1042" })
            .await
    })
    .await?;

    println!("Notification sent.");

    Ok(())
}
