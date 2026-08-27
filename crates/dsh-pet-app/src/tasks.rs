//! 异步任务：轮询 session/list + /api/remote.mux 事件流 + 定时心跳。
//!
//! 对应 main.js 的 pollSessions / connectMux / connectHost（v0.1.2-alpha.1 起双 WS 收敛为单事件流）。

use std::sync::Arc;
use std::time::Duration;

use dsh_pet_core::{Config, RpcClient, SseConnector, StateEvent};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// 轮询间隔
pub const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// 轮询 session/list（2s 间隔）
pub async fn poll_task(
    client: Arc<RpcClient>,
    tx: mpsc::Sender<StateEvent>,
    cancel: CancellationToken,
) {
    loop {
        match client.session_list().await {
            Ok(sessions) => {
                let _ = tx
                    .send(StateEvent::Poll {
                        sessions,
                        ok: true,
                        error: None,
                    })
                    .await;
            }
            Err(e) => {
                let _ = tx
                    .send(StateEvent::Poll {
                        sessions: vec![],
                        ok: false,
                        error: Some(e.to_string()),
                    })
                    .await;
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(POLL_INTERVAL) => {}
            _ = cancel.cancelled() => return,
        }
    }
}

/// WebSocket /api/remote.mux（审批/提问/运行状态实时推送）
///
/// waterfall 事件（approval/request、user-questions/request）需要回执
/// `{kind:'next'}` 透传，否则宿主 waterfall 链会一直等待本客户端，
/// 冻结真实 GUI 的审批/提问弹窗。
pub async fn remote_events_task(
    sse: Arc<SseConnector>,
    client: Arc<RpcClient>,
    tx: mpsc::Sender<StateEvent>,
    cancel: CancellationToken,
) {
    // ready 帧携带的 clientId，waterfall 回执时使用
    let event_client_id: Arc<std::sync::Mutex<Option<String>>> =
        Arc::new(std::sync::Mutex::new(None));

    let tx_for_frame = tx.clone();
    let client_for_frame = client.clone();
    let client_id_for_frame = event_client_id.clone();
    let client_for_reconnect = client.clone();
    let tx_for_reconnect = tx.clone();
    let client_id_for_reconnect = event_client_id.clone();

    sse.run(
        move |value| {
            let frame_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if frame_type == "ready" {
                if let Some(id) = value.get("clientId").and_then(|v| v.as_str()) {
                    *client_id_for_frame.lock().unwrap() = Some(id.to_string());
                }
            }
            if frame_type == "waterfall" {
                let client_id_snapshot = client_id_for_frame.lock().unwrap().clone();
                if let (Some(event_id), Some(client_id)) = (
                    value.get("eventId").and_then(|v| v.as_str()),
                    client_id_snapshot.as_deref(),
                ) {
                    let client = client_for_frame.clone();
                    let event_id = event_id.to_string();
                    let client_id = client_id.to_string();
                    tokio::spawn(async move {
                        if let Err(e) = client.event_next(&client_id, &event_id).await {
                            tracing::warn!("waterfall 回执失败 (eventId={event_id}): {e}");
                        }
                    });
                }
            }
            let _ = tx_for_frame.try_send(StateEvent::RemoteEvent(value));
        },
        Some(move || {
            // 重连后 clientId 失效，清空等待新 ready 帧
            *client_id_for_reconnect.lock().unwrap() = None;
            // 重连后立即轮询补基线（防止漏掉连接期间的翻转）
            let client = client_for_reconnect.clone();
            let tx = tx_for_reconnect.clone();
            tokio::spawn(async move {
                if let Ok(sessions) = client.session_list().await {
                    let _ = tx
                        .send(StateEvent::Poll {
                            sessions,
                            ok: true,
                            error: None,
                        })
                        .await;
                }
            });
        }),
        cancel,
    )
    .await;
}

/// 定时心跳（30s），用于 TTL 过期清理
pub async fn tick_task(tx: mpsc::Sender<StateEvent>, cancel: CancellationToken) {
    loop {
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(30)) => {
                let _ = tx.send(StateEvent::Tick).await;
            }
            _ = cancel.cancelled() => return,
        }
    }
}

/// 创建 RPC + 事件流客户端并 spawn 网络任务，返回用于取消的 CancellationToken。
///
/// endpoint（或 token）变更时调用此函数重建网络任务（热切换）。
pub fn spawn_network_tasks(
    rt: &tokio::runtime::Runtime,
    endpoint: &str,
    token: Option<String>,
    http: &reqwest::Client,
    event_tx: mpsc::Sender<StateEvent>,
) -> CancellationToken {
    let cancel = CancellationToken::new();
    rt.spawn(network_bootstrap(
        endpoint.to_string(),
        token,
        http.clone(),
        event_tx,
        cancel.clone(),
    ));
    cancel
}

/// 网络任务引导：换取会话 cookie（可选）→ 启动轮询 + 事件流任务。
///
/// DSH v0.1.2-alpha.1 起 /api 全部需要鉴权：无 token 时所有请求 401（Offline 气泡展示错误）。
async fn network_bootstrap(
    endpoint: String,
    token: Option<String>,
    http: reqwest::Client,
    event_tx: mpsc::Sender<StateEvent>,
    cancel: CancellationToken,
) {
    let base = RpcClient::new(endpoint.clone(), http);
    let cookie = match token.as_deref() {
        Some(token) if !token.is_empty() => match base.exchange_token(token).await {
            Ok(cookie) => Some(cookie),
            Err(e) => {
                tracing::error!(
                    "DSH token 交换失败（请核对 dsh web 启动 URL 中 ?token= 的值）: {e}"
                );
                None
            }
        },
        _ => {
            tracing::warn!(
                "未配置 DSH token：v0.1.2-alpha.1 起 /api 需要鉴权，请求将 401。\
                 请在配置文件 token 字段或 DSH_PET_TOKEN 环境变量填入 dsh web 启动 URL 中的 token"
            );
            None
        }
    };
    tracing::info!("网络任务启动: {endpoint}（鉴权: {}）", cookie.is_some());

    let client = Arc::new(base.with_cookie(cookie.clone()));
    let sse = Arc::new(SseConnector::new(
        format!("{endpoint}/api/remote.mux"),
        cookie,
    ));
    tokio::spawn(poll_task(client.clone(), event_tx.clone(), cancel.clone()));
    tokio::spawn(remote_events_task(sse, client, event_tx, cancel.clone()));
}

/// 校验 endpoint 字符串是否为合法的 http/https URL。
pub fn is_valid_endpoint(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty() && (s.starts_with("http://") || s.starts_with("https://"))
}

/// 确认 `Config::ENDPOINT_DEFAULT` 非空（编译期检查）。
const _: () = {
    assert!(!Config::ENDPOINT_DEFAULT.is_empty());
};
