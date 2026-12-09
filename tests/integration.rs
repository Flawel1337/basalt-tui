//! Hermetic integration tests: poll + action flows against the mock server.

mod common;

use basalt_tui::api::{ApiError, BasaltClient};
use basalt_tui::state::{App, ConnState, Instance};

#[tokio::test]
async fn poll_flow_metrics_slots_logs() {
    let srv = common::MockServer::start();
    let client = BasaltClient::new(&srv.url, Some("test-key".into())).unwrap();
    let m = client.metrics().await.unwrap();
    let s = client.slots().await.unwrap();
    let l = client.logs(10).await.unwrap();

    let mut app = App::new(vec![Instance::new("mock", srv.url.clone())]);
    // Same application path the event loop uses for poll messages.
    app.apply_metrics(0, &m);
    app.apply_slots(0, &s);
    app.apply_logs(0, &l);

    let inst = app.active_instance();
    assert_eq!(inst.conn, ConnState::Live);
    assert_eq!(inst.model.as_deref(), Some("MockModel"));
    assert_eq!(inst.decode_tps, Some(250.5));
    assert_eq!(inst.prefill_tps, Some(1800.0));
    assert!(!app.rings.decode.is_empty());
    assert!(!inst.requests.is_empty());
    assert!(inst.slots.is_some());
    assert!(inst.logs.is_some());

    let reqs = srv.requests.lock().unwrap();
    assert!(reqs.iter().any(|r| r.starts_with("GET /metrics")));
    assert!(reqs.iter().any(|r| r.starts_with("GET /slots")));
    assert!(reqs.iter().any(|r| r.starts_with("GET /api/logs")));
}

#[tokio::test]
async fn action_flow() {
    let srv = common::MockServer::start();
    let client = BasaltClient::new(&srv.url, None).unwrap();
    assert!(client.unload().await.is_ok());
    assert!(client.load().await.is_ok());
    assert!(client.clear_monitor().await.is_ok());
    assert!(client.sleep().await.is_ok());
    assert!(client.wake().await.is_ok());

    let reqs = srv.requests.lock().unwrap();
    assert!(reqs.iter().any(|r| r == "POST /unload"));
    assert!(reqs.iter().any(|r| r == "POST /load"));
    assert!(reqs.iter().any(|r| r == "POST /api/monitor/clear"));
    assert!(reqs.iter().any(|r| r == "POST /sleep"));
    assert!(reqs.iter().any(|r| r == "POST /wake"));
}

#[tokio::test]
async fn health_flow_for_idle_instances() {
    let srv = common::MockServer::start();
    let client = BasaltClient::new(&srv.url, None).unwrap();
    let h = client.health().await.unwrap();
    let mut app = App::new(vec![Instance::new("mock", srv.url.clone())]);
    app.apply_health(0, &h);
    let inst = app.active_instance();
    assert_eq!(inst.conn, ConnState::Live);
    assert_eq!(inst.loaded, Some(true));
    let reqs = srv.requests.lock().unwrap();
    assert!(reqs.iter().any(|r| r == "GET /health"));
}

#[tokio::test]
async fn failure_states() {
    let mut app = App::new(vec![Instance::new("mock", "http://x")]);
    app.mark_failed(0, "unauthorized: HTTP 401");
    assert_eq!(app.active_instance().conn, ConnState::Unauthorized);
    app.mark_failed(0, "network: connection refused");
    assert_eq!(app.active_instance().conn, ConnState::Offline);
    // Malformed JSON: skip snapshot, keep last data, one note.
    app.mark_failed(0, "bad json: expected value at line 1 column 1");
    assert_eq!(app.active_instance().conn, ConnState::Live);
    assert!(app.active_instance().detail.is_some());
}

#[tokio::test]
async fn offline_client_never_panics() {
    let client = BasaltClient::new("http://127.0.0.1:1", None).unwrap();
    let err = client.metrics().await.unwrap_err();
    assert!(matches!(err, ApiError::Network(_)));
    let err = client.unload().await.unwrap_err();
    assert!(matches!(err, ApiError::Network(_)));
}
