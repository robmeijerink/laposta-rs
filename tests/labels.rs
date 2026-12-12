mod common;

use common::{error, respond, setup};
use laposta_rs::{Error, ErrorCode, LabelColor, LabelId, ListId, NewLabel, UpdateLabel};
use wiremock::matchers::{body_string, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, ResponseTemplate};

fn list_id() -> ListId {
    ListId::new("BaImMu3JZA")
}

#[tokio::test]
async fn crud() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/v2/label"))
        .and(body_string("color=green&list_id=BaImMu3JZA&name=Customer"))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/label/12"))
        .and(query_param("list_id", "BaImMu3JZA"))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/label"))
        .and(query_param("list_id", "BaImMu3JZA"))
        .respond_with(respond("labels"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v2/label/12"))
        .and(body_string(
            "color=blue&list_id=BaImMu3JZA&name=Regular+customer",
        ))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/v2/label/12"))
        .and(query_param("list_id", "BaImMu3JZA"))
        .and(query_param_is_missing("force"))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;

    let labels = client.labels();
    let label = labels
        .create(
            &list_id(),
            &NewLabel::new("Customer").color(LabelColor::Green),
        )
        .await
        .unwrap();
    assert_eq!(label.label_id, LabelId::new(12));
    assert_eq!(label.color, Some(LabelColor::Green));
    assert_eq!(label.members.active, 312);
    assert!(!label.restored);

    labels.get(&list_id(), LabelId::new(12)).await.unwrap();

    let all = labels.all(&list_id()).await.unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].name, "VIP");
    assert_eq!(all[1].color, None);

    labels
        .update(
            &list_id(),
            LabelId::new(12),
            &UpdateLabel::new()
                .name("Regular customer")
                .color(LabelColor::Blue),
        )
        .await
        .unwrap();
    labels.delete(&list_id(), LabelId::new(12)).await.unwrap();
}

#[tokio::test]
async fn clear_color_sends_an_empty_value() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/v2/label/12"))
        .and(body_string("color=&list_id=BaImMu3JZA"))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;

    client
        .labels()
        .update(
            &list_id(),
            LabelId::new(12),
            &UpdateLabel::new().clear_color(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn force_delete_and_details_of_a_label_in_use() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/label/12"))
        .and(query_param_is_missing("force"))
        .respond_with(error(
            400,
            r#"{"error":{"type":"invalid_input","message":"Label is in use by a segment, campaign or automation; add force=true to delete it anyway","parameter":"label_id","code":999,"details":{"segments":[{"segment_id":"pDrp5KOD0z","name":"Customers in Utrecht"}],"campaigns":[],"automations":[]}}}"#,
        ))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/v2/label/12"))
        .and(query_param("force", "true"))
        .respond_with(respond("label"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client
        .labels()
        .delete(&list_id(), LabelId::new(12))
        .await
        .unwrap_err();
    let api = err.as_api().expect("api error");
    assert_eq!(api.code, Some(ErrorCode::Other));
    let details = api.details.as_ref().expect("details");
    assert_eq!(details["segments"][0]["name"], "Customers in Utrecht");

    client
        .labels()
        .force_delete(&list_id(), LabelId::new(12))
        .await
        .unwrap();
}

#[tokio::test]
async fn restored_flag_is_read_next_to_the_label() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/v2/label"))
        .respond_with(ResponseTemplate::new(201).set_body_string(
            r#"{"label":{"label_id":"12","list_id":"BaImMu3JZA","name":"Customer","color":null,"members":{"active":"3"},"state":"active"},"restored":true}"#,
        ))
        .mount(&server)
        .await;

    let label = client
        .labels()
        .create(&list_id(), &NewLabel::new("Customer"))
        .await
        .unwrap();
    assert!(label.restored);
    assert_eq!(label.label_id.get(), 12);
    assert_eq!(label.members.active, 3);
}

#[tokio::test]
async fn invalid_input_is_rejected_without_a_request() {
    let (_server, client) = setup().await;
    let labels = client.labels();
    for name in ["", "   ", &"x".repeat(41)] {
        let err = labels
            .create(&list_id(), &NewLabel::new(name))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::InvalidInput(_)), "{name:?}");
    }
    let err = labels
        .update(&list_id(), LabelId::new(12), &UpdateLabel::new())
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidInput(_)));
    let err = labels
        .create(
            &list_id(),
            &NewLabel::new("Customer").color(LabelColor::Unknown),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidInput(_)));
    // The limit counts characters, not bytes: forty `é` reach the server
    // (which has no mock here and answers 404).
    let err = labels
        .create(&list_id(), &NewLabel::new("é".repeat(40)))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Api(_)), "{err:?}");
}

#[tokio::test]
async fn unknown_colors_decode_as_unknown() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/label/12"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"label":{"label_id":12,"list_id":"BaImMu3JZA","name":"New","color":"gold"}}"#,
        ))
        .mount(&server)
        .await;

    let label = client
        .labels()
        .get(&list_id(), LabelId::new(12))
        .await
        .unwrap();
    assert_eq!(label.color, Some(LabelColor::Unknown));
}
