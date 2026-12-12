mod common;

use common::{error, respond, setup};
use laposta_rs::{AutomationId, AutomationStatus, Error, ErrorCode};
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, ResponseTemplate};

fn automation_id() -> AutomationId {
    AutomationId::new("pdq4k7wqcm")
}

#[tokio::test]
async fn get_and_list() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/automation/pdq4k7wqcm"))
        .respond_with(respond("automation"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/automation"))
        .and(query_param_is_missing("status"))
        .respond_with(respond("automations"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/automation"))
        .and(query_param("status", "inactive"))
        .respond_with(respond("automations"))
        .expect(1)
        .mount(&server)
        .await;

    let automations = client.automations();
    let automation = automations.get(&automation_id()).await.unwrap();
    assert_eq!(automation.name, "Welkomstreeks");
    assert_eq!(automation.status, AutomationStatus::Active);
    assert_eq!(automation.started, 1284);
    assert_eq!(automation.warning, None);

    assert_eq!(automations.all().await.unwrap().len(), 1);
    automations
        .all_with_status(AutomationStatus::Inactive)
        .await
        .unwrap();

    let err = automations
        .all_with_status(AutomationStatus::Unknown)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidInput(_)));
}

#[tokio::test]
async fn actions_post_to_their_own_path() {
    let (server, client) = setup().await;
    for action in ["start", "stop", "refresh"] {
        Mock::given(method("POST"))
            .and(path(format!("/v2/automation/pdq4k7wqcm/action/{action}")))
            .respond_with(respond("automation"))
            .expect(1)
            .mount(&server)
            .await;
    }

    let automations = client.automations();
    automations.start(&automation_id()).await.unwrap();
    automations.stop(&automation_id()).await.unwrap();
    automations.refresh(&automation_id()).await.unwrap();
}

#[tokio::test]
async fn warning_next_to_the_automation_is_kept() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/v2/automation/pdq4k7wqcm/action/start"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"automation":{"automation_id":"pdq4k7wqcm","status":"active","started":"0"},"warning":"This automation can start itself again"}"#,
        ))
        .mount(&server)
        .await;

    let automation = client.automations().start(&automation_id()).await.unwrap();
    assert_eq!(
        automation.warning.as_deref(),
        Some("This automation can start itself again")
    );
}

#[tokio::test]
async fn failed_check_carries_details() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/v2/automation/pdq4k7wqcm/action/start"))
        .respond_with(error(
            400,
            r#"{"error":{"type":"invalid_input","message":"Could not activate automation. Take a look at the automation to see what is wrong.","code":999,"parameter":"automation_id","details":[{"part":"start","block_id":"3","block":"subscribed","reason":"list_deleted","message":"This list is deleted"}]}}"#,
        ))
        .mount(&server)
        .await;

    let err = client
        .automations()
        .start(&automation_id())
        .await
        .unwrap_err();
    let api = err.as_api().expect("api error");
    assert_eq!(api.code, Some(ErrorCode::Other));
    let details = api.details.as_ref().expect("details");
    assert_eq!(details[0]["reason"], "list_deleted");
}

#[tokio::test]
async fn unknown_status_decodes_as_unknown() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/automation/pdq4k7wqcm"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"automation":{"automation_id":"pdq4k7wqcm","status":"archived"}}"#,
        ))
        .mount(&server)
        .await;

    let automation = client.automations().get(&automation_id()).await.unwrap();
    assert_eq!(automation.status, AutomationStatus::Unknown);
}
