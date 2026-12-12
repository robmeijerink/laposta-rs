//! Runs against the real API. Needs `LAPOSTA_API_KEY`:
//! `LAPOSTA_API_KEY=... cargo test --test live -- --ignored`

use futures::TryStreamExt;
use laposta_rs::{
    AutomationStatus, CampaignQuery, CampaignStatus, Client, Email, LabelColor, Limit, MemberQuery,
    NewField, NewFieldKind, NewLabel, NewList, NewMember, ReportQuery, SyncAction, SyncMember,
    SyncMembers, UpdateLabel, UpdateMember, WritableMemberState,
};

/// Loads a `.env` file from the working directory, once, before the first variable is read.
/// Variables that are already set win over the file.
fn load_env() {
    static LOAD: std::sync::Once = std::sync::Once::new();
    LOAD.call_once(|| {
        dotenvy::dotenv().ok();
    });
}

/// Waits out the rate limit (30 requests per minute on free accounts), so
/// that the cleanup at the end of a test is not refused.
fn live_client(key: String) -> Client {
    Client::builder()
        .api_key(key)
        .max_retries(5)
        .build()
        .unwrap()
}

#[tokio::test]
#[ignore = "talks to the real Laposta API"]
async fn list_field_member_round_trip() {
    load_env();
    let key = std::env::var("LAPOSTA_API_KEY").expect("LAPOSTA_API_KEY must be set");
    let client = live_client(key);

    let list = client
        .lists()
        .create(&NewList::new("laposta-rs live test"))
        .await
        .unwrap();
    let result = async {
        let field = client
            .fields()
            .create(
                &list.list_id,
                &NewField::new("Nickname", NewFieldKind::Text),
            )
            .await?;
        let email = Email::parse("live-test@example.net").unwrap();
        let member = client
            .members()
            .create(
                &list.list_id,
                &NewMember::new(email.clone(), std::net::Ipv4Addr::new(198, 51, 100, 10))
                    .custom_field(field.custom_name.clone(), "Tester")
                    .ignore_doubleoptin(true),
            )
            .await?;
        assert_eq!(member.custom_fields[&field.custom_name], "Tester");

        let fetched = client.members().get(&list.list_id, &email).await?;
        assert_eq!(fetched.member_id, member.member_id);

        let updated = client
            .members()
            .update(
                &list.list_id,
                &member.member_id,
                &UpdateMember::new().state(WritableMemberState::Unsubscribed),
            )
            .await?;
        assert_eq!(updated.state, laposta_rs::MemberState::Unsubscribed);
        Ok::<_, laposta_rs::Error>(())
    }
    .await;

    client.lists().delete(&list.list_id).await.unwrap();
    result.unwrap();
}

#[tokio::test]
#[ignore = "talks to the real Laposta API"]
async fn labels_round_trip() {
    load_env();
    let key = std::env::var("LAPOSTA_API_KEY").expect("LAPOSTA_API_KEY must be set");
    let client = live_client(key);

    let list = client
        .lists()
        .create(&NewList::new("laposta-rs live test labels"))
        .await
        .unwrap();
    let result = async {
        let labels = client.labels();
        let label = labels
            .create(
                &list.list_id,
                &NewLabel::new("Customer").color(LabelColor::Green),
            )
            .await?;
        assert_eq!(label.name, "Customer");
        assert_eq!(label.color, Some(LabelColor::Green));
        assert!(!label.restored);

        // Creating it again returns the same label.
        let again = labels
            .create(&list.list_id, &NewLabel::new("customer"))
            .await?;
        assert_eq!(again.label_id, label.label_id);
        labels.create(&list.list_id, &NewLabel::new("Lead")).await?;

        let email = Email::parse("live-test-labels@example.net").unwrap();
        let member = client
            .members()
            .create(
                &list.list_id,
                &NewMember::new(email, std::net::Ipv4Addr::new(198, 51, 100, 10))
                    .add_label("Customer")
                    .add_label("Lead")
                    .ignore_doubleoptin(true),
            )
            .await?;
        let member = client
            .members()
            .update(
                &list.list_id,
                &member.member_id,
                &UpdateMember::new().remove_label("Lead"),
            )
            .await?;
        assert_eq!(
            member.custom_fields["labels"],
            serde_json::json!(["Customer"])
        );

        let with_label: Vec<_> = client
            .members()
            .stream(&list.list_id, MemberQuery::new().label("Customer"))
            .try_collect()
            .await?;
        assert_eq!(with_label.len(), 1);

        // In a bulk sync an unknown name is created. Bulk requests have to be
        // enabled for the account; without that the API answers 401.
        let sync = client
            .lists()
            .sync_members(
                &list.list_id,
                &SyncMembers::new(SyncAction::Update)
                    .member(SyncMember::existing(&member.member_id).add_label("Trade fair, 2026")),
            )
            .await;
        match sync {
            Ok(_) => {
                let all = labels.all(&list.list_id).await?;
                assert!(all.iter().any(|l| l.name == "Trade fair, 2026"), "{all:?}");
            }
            Err(e) if e.is_unauthorized() => println!("skipped bulk sync: {e}"),
            Err(e) => return Err(e),
        }

        let fetched = labels.get(&list.list_id, label.label_id).await?;
        assert_eq!(fetched.members.active, 1);

        let renamed = labels
            .update(
                &list.list_id,
                label.label_id,
                &UpdateLabel::new().name("Regular customer").clear_color(),
            )
            .await?;
        assert_eq!(renamed.name, "Regular customer");
        assert_eq!(renamed.color, None);

        let deleted = labels.delete(&list.list_id, label.label_id).await?;
        assert_eq!(deleted.state, "deleted");

        // Adding the name again brings the deleted label back.
        let restored = labels
            .create(&list.list_id, &NewLabel::new("Regular customer"))
            .await?;
        assert_eq!(restored.label_id, label.label_id);
        assert!(restored.restored);
        Ok::<_, laposta_rs::Error>(())
    }
    .await;

    client.lists().delete(&list.list_id).await.unwrap();
    result.unwrap();
}

/// Only reads: automations are listed, not started or stopped.
#[tokio::test]
#[ignore = "talks to the real Laposta API"]
async fn listings_page_like_all() {
    load_env();
    let key = std::env::var("LAPOSTA_API_KEY").expect("LAPOSTA_API_KEY must be set");
    let client = live_client(key);
    // Small pages, so that paging happens even on an account with few campaigns.
    let two = Limit::new(2).unwrap();

    let automations = client.automations().all().await.unwrap();
    for automation in automations.iter().take(3) {
        let fetched = client
            .automations()
            .get(&automation.automation_id)
            .await
            .unwrap();
        assert_eq!(fetched.name, automation.name);
    }

    let campaigns = client.campaigns().all().await.unwrap();
    let streamed: Vec<_> = client
        .campaigns()
        .stream(CampaignQuery::new().limit(two))
        .try_collect()
        .await
        .unwrap();
    assert_eq!(streamed.len(), campaigns.len());
    let page = client
        .campaigns()
        .list(&CampaignQuery::new().limit(two))
        .await
        .unwrap();
    assert!(page.pagination.is_some());
    assert_eq!(page.next_cursor().is_some(), campaigns.len() > 2);

    let mut by_status = 0;
    for status in [CampaignStatus::Draft, CampaignStatus::Sent] {
        let page = client
            .campaigns()
            .list(&CampaignQuery::new().status(status))
            .await
            .unwrap();
        by_status += page.data.len();
    }
    assert!(by_status <= campaigns.len());
    for status in [AutomationStatus::Active, AutomationStatus::Inactive] {
        client.automations().all_with_status(status).await.unwrap();
    }

    let reports = client.reports().all().await.unwrap();
    let streamed: Vec<_> = client
        .reports()
        .stream(ReportQuery::new().limit(two))
        .try_collect()
        .await
        .unwrap();
    assert_eq!(streamed.len(), reports.len());

    println!(
        "{} automations, {} campaigns, {} reports",
        automations.len(),
        campaigns.len(),
        reports.len()
    );
}
