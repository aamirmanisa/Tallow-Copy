use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

#[tokio::test]
async fn password_auth_routes_are_not_registered() {
    let app = hackthecart_api::test_app().await;

    let attempts = [
        ("POST", "/auth/password/register"),
        ("POST", "/auth/password/login"),
        ("POST", "/auth/password/reset"),
        ("POST", "/auth/password/forgot"),
    ];

    for (method, uri) in attempts {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::NOT_FOUND,
            "expected {uri} to be absent from auth surface"
        );
    }
}

#[tokio::test]
async fn passwordless_auth_routes_exist() {
    let app = hackthecart_api::test_app().await;

    let requests = [
        Request::builder()
            .method("POST")
            .uri("/auth/passkey/register/start")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"username":"route-check"}"#))
            .unwrap(),
        Request::builder()
            .method("POST")
            .uri("/auth/magic-link/request")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"email":"route-check@example.com"}"#))
            .unwrap(),
        Request::builder()
            .method("GET")
            .uri("/auth/magic-link/verify?token=fake")
            .body(Body::empty())
            .unwrap(),
    ];

    for req in requests {
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_ne!(
            resp.status(),
            StatusCode::NOT_FOUND,
            "expected auth endpoint to exist"
        );
    }
}
