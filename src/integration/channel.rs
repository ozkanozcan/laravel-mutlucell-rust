use ::laravel::notification;

use crate::client::MutlucellClient;
use crate::message::MutlucellMessage;

/// The `mutlucell` notification channel.
///
/// A notification builds a [`MutlucellMessage`] with `#[via(Mutlucell)]`, and the notifiable
/// implements `Receives<Mutlucell>` to return its phone number (any Turkish format: `0532...`,
/// `+90532...`, `532...`). The message's own [`to`](MutlucellMessage::to) wins over the route.
/// Return `None` from `route` to skip SMS for that notifiable.
#[derive(Debug, Clone, Copy)]
pub struct Mutlucell;

#[notification::channel(name = "mutlucell")]
impl Mutlucell {
    async fn send(route: String, message: MutlucellMessage) -> ::laravel::Result<()> {
        let client = ::laravel::resolve::<MutlucellClient>().await?;

        client.deliver(Some(&route), message).await?;

        Ok(())
    }

    fn check(message: &MutlucellMessage) -> ::laravel::Result<()> {
        if message.get_text().unwrap_or_default().is_empty() {
            return Err(::laravel::abort_with(500, "a Mutlucell message needs text"));
        }

        Ok(())
    }
}
