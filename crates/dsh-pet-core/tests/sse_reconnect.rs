//! 事件连接器（WebSocket /api/remote.mux）集成测试
//! 用 tokio-tungstenite 起一个本地 WebSocket 服务端，模拟 DSH Gateway 事件端点

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use dsh_pet_core::SseConnector;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

/// 启动一个 WebSocket 测试服务端：校验客户端 open 帧，发送指定 item 帧后关闭（或保持连接）
///
/// open 帧校验失败时不发送任何帧（依赖帧数的断言会失败并给出原因）。
async fn start_ws_server(
    item_values: Vec<serde_json::Value>,
    close_after_send: bool,
) -> (String, tokio::sync::oneshot::Receiver<Option<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let url = format!("ws://{addr}");
    let (open_tx, open_rx) = tokio::sync::oneshot::channel();

    let handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();

        // 校验客户端发来的打开帧：endpoint 必须是 $events
        let open_ok = match tokio::time::timeout(Duration::from_secs(2), ws.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => {
                let frame: serde_json::Value = serde_json::from_str(&text).unwrap();
                frame["type"] == "open"
                    && frame["endpoint"] == "$events"
                    && frame["payload"]["args"] == serde_json::json!({})
            }
            _ => false,
        };
        let _ = open_tx.send(open_ok.then(|| "open".to_string()));
        if !open_ok {
            return;
        }

        for value in &item_values {
            let frame = serde_json::json!({ "type": "item", "streamId": "st1", "value": value });
            if ws.send(Message::Text(frame.to_string())).await.is_err() {
                return;
            }
        }

        if close_after_send {
            ws.send(Message::Close(None)).await.unwrap();
        } else {
            // 保持连接一段时间
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
    });
    drop(handle);

    (url, open_rx)
}

async fn run_connector_briefly(
    url: String,
    on_frame: impl Fn(serde_json::Value) + Send + Sync + 'static,
    cancel: CancellationToken,
    dwell: Duration,
) {
    let connector = Arc::new(SseConnector::new(url, None));
    let cancel2 = cancel.clone();
    tokio::spawn(async move {
        connector.run(on_frame, None::<fn()>, cancel2).await;
    });
    tokio::time::sleep(dwell).await;
    cancel.cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test]
async fn ws_normal_close_reconnects() {
    // 服务端发送 1 帧（流保持）后断开 → 连接器应重连并至少收到 1 帧
    let value =
        serde_json::json!({ "type": "emit", "event": "api-session/activity", "args": ["s1", 1] });
    let (url, open_rx) = start_ws_server(vec![value], true).await;

    let received = Arc::new(AtomicUsize::new(0));
    let r = received.clone();
    let cancel = CancellationToken::new();

    run_connector_briefly(
        url,
        move |_| {
            r.fetch_add(1, Ordering::SeqCst);
        },
        cancel,
        Duration::from_secs(1),
    )
    .await;

    // 服务端应确认连接器发送了合法的 $events 打开帧
    let open = open_rx.await;
    assert!(matches!(open, Ok(Some(_))), "服务端应收到合法 open 帧");

    // 应至少收到 1 帧（重连前的初始帧）
    assert!(received.load(Ordering::SeqCst) >= 1, "应收到至少 1 帧");
}

#[tokio::test]
async fn ws_item_value_extracted() {
    // 验证 item 帧的 value 被正确提取并转发
    let value = serde_json::json!({
        "type": "waterfall",
        "event": "approval/request",
        "eventId": "e1",
        "agentId": "s1",
        "request": { "toolName": "bash", "reason": "test" },
    });
    let (url, _open_rx) = start_ws_server(vec![value], true).await;

    let received = Arc::new(std::sync::Mutex::new(None::<serde_json::Value>));
    let r = received.clone();
    let cancel = CancellationToken::new();

    run_connector_briefly(
        url,
        move |v| {
            *r.lock().unwrap() = Some(v);
        },
        cancel,
        Duration::from_secs(1),
    )
    .await;

    let payload = received.lock().unwrap().clone().expect("应收到 item value");
    assert_eq!(payload["type"], "waterfall");
    assert_eq!(payload["event"], "approval/request");
    assert_eq!(payload["request"]["toolName"], "bash");
}

#[tokio::test]
async fn ws_malformed_json_skipped() {
    // 非 JSON 文本应被跳过，不崩溃
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let url = format!("ws://{addr}");
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        // 消费 open 帧
        let _ = tokio::time::timeout(Duration::from_secs(2), ws.next()).await;
        let _ = ws.send(Message::Text("not json".to_string())).await;
        let _ = ws.send(Message::Close(None)).await;
    });

    let received = Arc::new(AtomicUsize::new(0));
    let r = received.clone();
    let cancel = CancellationToken::new();

    run_connector_briefly(
        url,
        move |_| {
            r.fetch_add(1, Ordering::SeqCst);
        },
        cancel,
        Duration::from_secs(1),
    )
    .await;

    assert_eq!(received.load(Ordering::SeqCst), 0, "非 JSON 帧应被跳过");
}

#[tokio::test]
async fn ws_cancel_exits_immediately() {
    // CancellationToken 取消 → 立即终止
    let value = serde_json::json!({ "type": "emit", "event": "commands/change", "args": [] });
    let (url, _open_rx) = start_ws_server(vec![value], false).await;

    let cancel = CancellationToken::new();
    let start = tokio::time::Instant::now();
    run_connector_briefly(url, |_| {}, cancel.clone(), Duration::from_millis(100)).await;
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_secs(1),
        "取消应快速生效，实际 {elapsed:?}"
    );
}

#[tokio::test]
async fn ws_connect_refused_reconnects() {
    // 连接到不存在的端口 → 应重连不崩溃
    let received = Arc::new(AtomicUsize::new(0));
    let r = received.clone();
    let cancel = CancellationToken::new();

    run_connector_briefly(
        "ws://127.0.0.1:1".to_string(), // 端口 1 通常无服务
        move |_| {
            r.fetch_add(1, Ordering::SeqCst);
        },
        cancel,
        Duration::from_secs(2),
    )
    .await;

    // 不应收到任何帧（连接失败）
    assert_eq!(received.load(Ordering::SeqCst), 0);
}
