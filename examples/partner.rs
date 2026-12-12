//! Partner API keys: one key for all accounts of a partner environment.
//!
//! `LAPOSTA_PARTNER_KEY=... cargo run --example partner`

use laposta_rs::Client;

#[tokio::main]
async fn main() -> laposta_rs::Result<()> {
    let partner = Client::new(std::env::var("LAPOSTA_PARTNER_KEY").expect("LAPOSTA_PARTNER_KEY"));

    // The accounts are fetched without an account. The API allows this 30
    // times per minute, so keep the result around.
    let accounts = partner.partner().accounts().await?;
    for account in &accounts {
        let blocked = if account.blocked || account.blocked_api {
            " (blocked)"
        } else {
            ""
        };
        println!("{}: {}{blocked}", account.account_id, account.name);
    }

    // Every other request is made in one account. `with_account` returns a
    // client for it that shares the connection pool.
    for account in accounts.iter().filter(|a| !a.blocked && !a.blocked_api) {
        let client = partner.with_account(account.account_id.clone());
        match client.lists().all().await {
            Ok(lists) => println!("{} has {} lists", account.name, lists.len()),
            // A 403 means the key lacks the right; the message names it.
            Err(e) if e.is_forbidden() => println!("{}: {e}", account.name),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
