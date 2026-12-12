mod common;

use common::{AUTH, respond, setup};
use laposta_rs::{AccountId, Client};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer};

/// `test-key:wkq4mzhd2x`
const ACCOUNT_AUTH: &str = "Basic dGVzdC1rZXk6d2txNG16aGQyeA==";

#[tokio::test]
async fn accounts_are_listed_without_an_account() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/partner/accounts"))
        .and(header("authorization", AUTH))
        .respond_with(respond("partner_accounts"))
        .expect(2)
        .mount(&server)
        .await;

    let accounts = client.partner().accounts().await.unwrap();
    assert_eq!(accounts.len(), 2);
    assert_eq!(accounts[0].account_id, AccountId::new("wkq4mzhd2x"));
    assert_eq!(accounts[0].name, "Bakery The Mill");
    assert!(accounts[1].blocked_api);

    // Also on a client that works in an account, the password stays empty.
    client
        .with_account(accounts[0].account_id.clone())
        .partner()
        .accounts()
        .await
        .unwrap();
}

#[tokio::test]
async fn with_account_sends_the_account_as_password() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/list"))
        .and(header("authorization", ACCOUNT_AUTH))
        .respond_with(respond("lists"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/list"))
        .and(header("authorization", AUTH))
        .respond_with(respond("lists"))
        .expect(1)
        .mount(&server)
        .await;

    let in_account = client.with_account("wkq4mzhd2x");
    assert_eq!(
        in_account.account_id().map(AccountId::as_str),
        Some("wkq4mzhd2x")
    );
    in_account.lists().all().await.unwrap();

    // The original client is unchanged.
    assert!(client.account_id().is_none());
    client.lists().all().await.unwrap();
}

#[tokio::test]
async fn builder_sets_the_account() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/list"))
        .and(header("authorization", ACCOUNT_AUTH))
        .respond_with(respond("lists"))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .api_key("test-key")
        .account_id("wkq4mzhd2x")
        .base_url(format!("{}/v2/", server.uri()))
        .build()
        .unwrap();
    client.lists().all().await.unwrap();
    assert!(format!("{client:?}").contains("wkq4mzhd2x"));
}

#[test]
fn empty_account_means_no_account() {
    let client = Client::builder()
        .api_key("test-key")
        .account_id("")
        .build()
        .unwrap();
    assert!(client.account_id().is_none());
    assert!(client.with_account("").account_id().is_none());
}
