use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::client::MutlucellClient;
use crate::message::MutlucellMessage;

const DEFAULT_TEST_MESSAGE: &str = "Laravel Mutlucell: yapılandırmanız doğru, SMS gönderimi hazır.";

/// Check your Mutlucell configuration: query the credit and originators, and optionally send a test SMS.
#[command("mutlucell:test")]
pub async fn mutlucell_test(
    /// Send a test SMS to this number.
    #[arg(long)]
    to: Option<String>,
    /// Custom test message.
    #[arg(long)]
    message: Option<String>,
    console: &mut Console,
    client: Inject<MutlucellClient>,
) -> u8 {
    console.info("Testing Mutlucell connection...");

    match client.balance().await {
        Ok(balance) => {
            console.new_line();
            console.line(format!("Username: {}", client.config().username));
            console.line(format!("Credits: {}", balance.credits));
        }
        Err(error) => {
            console.error(format!("Could not connect to Mutlucell: {error}"));

            return 1;
        }
    }

    match client.originators().await {
        Ok(originators) if originators.is_empty() => console.line("Originators: none"),
        Ok(originators) => console.line(format!("Originators: {}", originators.join(", "))),
        Err(error) => console.warn(format!("Could not list the originators: {error}")),
    }

    console.new_line();

    let Some(to) = to.filter(|to| !to.is_empty()) else {
        console.warn("No number provided. Pass --to=05XXXXXXXXX to send a test SMS. Skipping message send.");

        return 0;
    };

    let text = message
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| DEFAULT_TEST_MESSAGE.to_owned());

    match client.send(&to, MutlucellMessage::create(text)).await {
        Ok(receipt) => {
            console.success(format!(
                "Test SMS sent to [{to}] successfully (package id: {}).",
                receipt.id
            ));

            0
        }
        Err(error) => {
            console.error(format!("Failed to send test SMS: {error}"));

            1
        }
    }
}
