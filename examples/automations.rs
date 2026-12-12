//! Automations: listing them and pausing and starting one.
//!
//! `LAPOSTA_API_KEY=... cargo run --example automations`
//!
//! Pass an automation id as argument to stop and start that automation:
//! `cargo run --example automations -- pdq4k7wqcm`. Without one the example
//! only lists.

use laposta_rs::{AutomationId, AutomationStatus, Client};

#[tokio::main]
async fn main() -> laposta_rs::Result<()> {
    let client = Client::new(std::env::var("LAPOSTA_API_KEY").expect("LAPOSTA_API_KEY"));

    for automation in client.automations().all().await? {
        println!(
            "{}: {} ({}, started {} times)",
            automation.automation_id, automation.name, automation.status, automation.started
        );
    }
    let active = client
        .automations()
        .all_with_status(AutomationStatus::Active)
        .await?;
    println!("{} active", active.len());

    let Some(id) = std::env::args().nth(1) else {
        return Ok(());
    };
    let id = AutomationId::new(id);
    let automation = client.automations().get(&id).await?;
    if automation.status == AutomationStatus::Active {
        client.automations().stop(&id).await?;
        println!("stopped {}", automation.name);
    }

    // Starting checks the automation first. When something is wrong, the
    // error's details list the problems, as the automation editor shows them.
    match client.automations().start(&id).await {
        Ok(automation) => {
            println!("started {}", automation.name);
            if let Some(warning) = automation.warning {
                println!("warning: {warning}");
            }
        }
        Err(e) => {
            let details = e.as_api().and_then(|api| api.details.clone());
            println!("could not start: {e}; details: {details:?}");
        }
    }
    Ok(())
}
