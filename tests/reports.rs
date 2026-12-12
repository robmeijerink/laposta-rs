mod common;

use common::{respond, setup};
use futures::TryStreamExt;
use laposta_rs::{CampaignId, Cursor, Limit, ReportQuery};
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn get_decodes_counts_and_ratios() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/report/njhgaf61ye"))
        .respond_with(respond("report"))
        .expect(1)
        .mount(&server)
        .await;

    let report = client
        .reports()
        .get(&CampaignId::new("njhgaf61ye"))
        .await
        .unwrap();
    assert_eq!(report.sent, 20882);
    assert_eq!(report.opened_unique, 5711);
    assert!((report.opened_ratio - 0.28).abs() < f64::EPSILON);
}

#[tokio::test]
async fn all_accepts_numbers_encoded_as_strings() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/report"))
        .respond_with(respond("reports"))
        .expect(1)
        .mount(&server)
        .await;

    let reports = client.reports().all().await.unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[1].sent, 6989);
    assert!((reports[0].accepted_ratio - 0.5).abs() < f64::EPSILON);
}

#[tokio::test]
async fn unparsable_counts_are_an_error_not_zero() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/report/c"))
        .respond_with(
            wiremock::ResponseTemplate::new(200).set_body_string(r#"{"report":{"sent":"n/a"}}"#),
        )
        .mount(&server)
        .await;

    let err = client
        .reports()
        .get(&CampaignId::new("c"))
        .await
        .unwrap_err();
    assert!(matches!(err, laposta_rs::Error::Decode { .. }));
}

#[tokio::test]
async fn list_pages_through_reports() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/report"))
        .and(query_param("limit", "1"))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"data":[{"report":{"campaign_id":"a","sent":1}}],"pagination":{"limit":1,"has_more":true,"next_cursor":"r2"}}"#,
        ))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/report"))
        .and(query_param("cursor", "r2"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"data":[{"report":{"campaign_id":"b","sent":"2"}}],"pagination":{"limit":1,"has_more":false,"next_cursor":null}}"#,
        ))
        .expect(2)
        .mount(&server)
        .await;

    let first = client
        .reports()
        .list(&ReportQuery::new().limit(Limit::new(1).unwrap()))
        .await
        .unwrap();
    assert_eq!(first.data[0].campaign_id.as_str(), "a");
    let cursor = first.next_cursor().cloned().expect("next cursor");
    assert_eq!(cursor, Cursor::new("r2"));

    let second = client
        .reports()
        .list(
            &ReportQuery::new()
                .limit(Limit::new(1).unwrap())
                .cursor(cursor),
        )
        .await
        .unwrap();
    assert_eq!(second.data[0].sent, 2);
    assert!(second.next_cursor().is_none());

    let all: Vec<u64> = client
        .reports()
        .stream(ReportQuery::new().limit(Limit::new(1).unwrap()))
        .map_ok(|r| r.sent)
        .try_collect()
        .await
        .unwrap();
    assert_eq!(all, [1, 2]);
}
