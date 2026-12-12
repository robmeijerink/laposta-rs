//! Labels: creating, renaming and deleting the labels of a list, and giving
//! them to members.
//!
//! `LAPOSTA_API_KEY=... LAPOSTA_LIST_ID=... cargo run --example labels`

use std::net::Ipv4Addr;

use futures::TryStreamExt;
use laposta_rs::{
    Client, Email, LabelColor, ListId, MemberQuery, NewLabel, NewMember, UpdateLabel, UpdateMember,
};

#[tokio::main]
async fn main() -> laposta_rs::Result<()> {
    let client = Client::new(std::env::var("LAPOSTA_API_KEY").expect("LAPOSTA_API_KEY"));
    let list_id = ListId::new(std::env::var("LAPOSTA_LIST_ID").expect("LAPOSTA_LIST_ID"));

    for label in client.labels().all(&list_id).await? {
        println!(
            "{}: {} ({} active members)",
            label.label_id, label.name, label.members.active
        );
    }

    // Creating a label that already exists returns the existing one, so this is safe to repeat.
    let label = client
        .labels()
        .create(
            &list_id,
            &NewLabel::new("laposta-rs example").color(LabelColor::Teal),
        )
        .await?;
    println!("created label {} ({})", label.label_id, label.name);

    // Members get or lose labels by name; their other labels stay.
    let email = Email::parse("laposta-rs-labels@example.net")?;
    let member = client
        .members()
        .create(
            &list_id,
            &NewMember::new(email, Ipv4Addr::new(198, 51, 100, 10))
                .add_label(&label.name)
                .upsert(true)
                .suppress_email_notification(true)
                .ignore_doubleoptin(true),
        )
        .await?;
    println!("member labels: {}", member.custom_fields["labels"]);

    let with_label: Vec<_> = client
        .members()
        .stream(&list_id, MemberQuery::new().label(&label.name))
        .try_collect()
        .await?;
    println!("{} members with the label", with_label.len());

    client
        .members()
        .update(
            &list_id,
            &member.member_id,
            &UpdateMember::new().remove_label(&label.name),
        )
        .await?;

    let label = client
        .labels()
        .update(
            &list_id,
            label.label_id,
            &UpdateLabel::new()
                .name("laposta-rs example (renamed)")
                .clear_color(),
        )
        .await?;
    println!("renamed to {}", label.name);

    // A label that is still used in a segment, campaign or automation is only
    // deleted with force_delete; the error's details say where it is used.
    match client.labels().delete(&list_id, label.label_id).await {
        Ok(_) => println!("deleted the label"),
        Err(e) => {
            let details = e.as_api().and_then(|api| api.details.clone());
            println!("not deleted: {e}; details: {details:?}");
        }
    }
    client.members().delete(&list_id, &member.member_id).await?;
    Ok(())
}
