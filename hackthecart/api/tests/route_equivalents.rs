use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_equivalents_returns_404_unknown() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/equivalents/nonexistent")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 404);
}
