//! Hermetic integration tests: poll + action flows against the mock server.

mod common;

use basalt_tui::api::{ApiError, BasaltClient};
use basalt_tui::state::{App, ConnState, Instance};

/// Task 4: digit keys select tabs — the `view_for_digit` mapping the
/// event loop binds `1`–`4` to (the harness has no key-application
/// helper, so the mapping function is tested directly).
#[test]
fn digit_keys_select_tabs() {
    use basalt_tui::state::{View, view_for_digit};
    // Digits map 1:1 onto the four tabs, in tab order.
    assert_eq!(view_for_digit('1'), Some(View::Requests));
    assert_eq!(view_for_digit('2'), Some(View::Slots));
    assert_eq!(view_for_digit('3'), Some(View::Hardware));
    assert_eq!(view_for_digit('4'), Some(View::Logs));
    assert_eq!(View::ALL[0], View::Requests);
    assert_eq!(View::ALL[3], View::Logs);
    // Non-tab chars and out-of-range digits are not tab keys.
    assert_eq!(view_for_digit('l'), None); // the old logs toggle is retired
    assert_eq!(view_for_digit('5'), None);
    assert_eq!(view_for_digit('x'), None);
    // The app defaults to the first tab.
    let app = App::new(vec![Instance::new("keys", "http://keys.invalid")]);
    assert_eq!(app.view, View::ALL[0]);
}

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

#[tokio::test]
async fn transient_status_cleared_after_successful_metrics() {
    let srv = common::MockServer::start();
    let client = BasaltClient::new(&srv.url, None).unwrap();
    let m = client.metrics().await.unwrap();
    let mut app = App::new(vec![
        Instance::new("mock", srv.url.clone()),
        Instance::new("mock2", srv.url.clone()),
    ]);
    // Pressing `r` sets the transient status in the event loop.
    app.status = Some("Refreshing...".into());
    app.dirty = true;
    // A poll for a NON-active instance must not retire the label.
    app.apply_metrics(1, &m);
    assert_eq!(app.status.as_deref(), Some("Refreshing..."));
    // A successful Metrics poll for the ACTIVE instance clears it.
    app.apply_metrics(0, &m);
    assert_eq!(app.status, None);
    assert!(app.dirty);
}

#[tokio::test]
async fn transient_status_cleared_after_evict_poll() {
    let srv = common::MockServer::start();
    let client = BasaltClient::new(&srv.url, None).unwrap();
    let h = client.health().await.unwrap();
    let mut app = App::new(vec![Instance::new("mock", srv.url.clone())]);
    // Pressing `x` (evict) sets the transient status in the event loop.
    app.status = Some("Evicting conversation cache...".into());
    app.dirty = true;
    // The next successful poll for the active instance retires the label.
    app.apply_health(0, &h);
    assert_eq!(app.status, None);
    assert!(app.dirty);
}

/// v8: RequestInfo extends the /metrics request entries with prompt/cache/
/// ttft/hit fields (plus `finish`, stored but undisplayed); missing fields
/// parse to None.
#[test]
fn request_info_parses_new_fields() {
    let mut app = App::new(vec![Instance::new("t", "http://t.invalid")]);
    app.apply_metrics(
        0,
        &serde_json::json!({
            "requests": [
                {
                    "id": "r_1", "path": "/v1/chat/completions", "slot": 1, "time": 1.0,
                    "duration_s": 2.0, "output_tokens": 376, "decode_tok_s": 222.1,
                    "prompt_tokens": 117898, "reused": 117608, "ttft_s": 0.34,
                    "hit_rate": 0.889, "finish": "stop"
                },
                {
                    "id": "r_2", "path": "/v1/completions", "time": 2.0
                }
            ]
        }),
    );
    let reqs = &app.active_instance().requests;
    assert_eq!(reqs.len(), 2);
    let ri = &reqs[0];
    assert_eq!(ri.id, "r_1");
    assert_eq!(ri.prompt_tokens, Some(117898));
    assert_eq!(ri.reused, Some(117608));
    assert_eq!(ri.ttft_s, Some(0.34));
    assert_eq!(ri.hit_rate, Some(0.889));
    assert_eq!(ri.finish.as_deref(), Some("stop"));
    // Missing optional fields -> None.
    let ri2 = &reqs[1];
    assert_eq!(ri2.prompt_tokens, None);
    assert_eq!(ri2.reused, None);
    assert_eq!(ri2.ttft_s, None);
    assert_eq!(ri2.hit_rate, None);
    assert_eq!(ri2.finish, None);
    assert_eq!(ri2.slot, None);
}
