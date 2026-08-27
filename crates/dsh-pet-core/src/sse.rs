//! 事件连接器：通过 WebSocket 连接 DSH 的 /api/remote.mux 端点（Gateway Remote 流多路复用）。
//!
//! DSH v0.1.2-alpha.1 起旧的 /api/events.mux、/api/events.host 双 WebSocket 下线，
//! 事件统一走 Gateway 单一 `/api/remote.mux`：
//! 客户端连接后发送一条打开帧 `{type:'open', streamId, endpoint:'$events', payload:{args:{}}}`，
//! 之后每条服务端文本消息是一个逻辑流帧：
//! `{type:'item', streamId, value}`（value 为 ready/emit/waterfall/cancel 事件帧）、
//! `{type:'end', streamId}` 或 `{type:'error', streamId, error}`。
//!
//! 连接器是单向消费端（server → client only）；`end`/`error` 视为流终止并断开重连。
//! 断线自动重连（3s 退避），支持 CancellationToken 取消。
//!
//! 注：类型名保留 `SseConnector` 是历史原因（spec 原假设为 SSE，实际一直是 WebSocket）。

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::http::{header::COOKIE, HeaderValue};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
use tokio_util::sync::CancellationToken;

/// Gateway 内部事件流端点（转发宿主 Cordis 事件）
pub const REMOTE_EVENT_STREAM_ENDPOINT: &str = "$events";

static STREAM_SEQ: AtomicU64 = AtomicU64::new(0);

/// 逻辑流帧分类结果
#[derive(Debug, Clone, PartialEq)]
pub enum StreamFrame {
    /// 事件载荷（item 帧的 value：ready/emit/waterfall/cancel）
    Item(serde_json::Value),
    /// 逻辑流终止（end / error 帧）→ 断开重连
    Terminal,
}

pub struct SseConnector {
    url: String,
    cookie: Option<String>,
}

impl SseConnector {
    pub fn new(url: String, cookie: Option<String>) -> Self {
        Self { url, cookie }
    }

    /// 主循环：连接 → 读帧 → 断开后退避 3s 重连，直到 cancel。
    ///
    /// - `on_frame`：每收到一个 item 帧的事件载荷调用
    /// - `on_reconnect`：每次断开重连前调用（用于清空 pending 状态等）
    pub async fn run<F, G>(&self, on_frame: F, on_reconnect: Option<G>, cancel: CancellationToken)
    where
        F: Fn(serde_json::Value) + Send + Sync + 'static,
        G: Fn() + Send + Sync + 'static,
    {
        loop {
            match self.connect_and_read(&on_frame).await {
                Ok(()) => tracing::info!("WebSocket {} 流正常结束", self.url),
                Err(e) => {
                    if cancel.is_cancelled() {
                        return;
                    }
                    tracing::warn!("WebSocket {} 错误: {e}", self.url);
                }
            }
            if cancel.is_cancelled() {
                return;
            }
            if let Some(g) = &on_reconnect {
                g();
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(3)) => {}
                _ = cancel.cancelled() => return,
            }
        }
    }

    /// 单次连接：WebSocket 握手 → 发送 $events 打开帧 → 读逻辑流帧
    async fn connect_and_read<F: Fn(serde_json::Value)>(&self, on_frame: &F) -> Result<()> {
        // http:// → ws://, https:// → wss://
        let ws_url = self
            .url
            .replace("https://", "wss://")
            .replace("http://", "ws://");

        tracing::debug!("WebSocket 连接 {ws_url}");
        let mut request = ws_url.into_client_request()?;
        if let Some(cookie) = &self.cookie {
            request
                .headers_mut()
                .insert(COOKIE, HeaderValue::from_str(cookie)?);
        }

        let (ws_stream, response) = tokio_tungstenite::connect_async(request).await?;
        tracing::info!("WebSocket {} 已连接 (HTTP {})", self.url, response.status());

        let mut stream = ws_stream;

        // 打开 $events 转发事件流
        let stream_id = format!(
            "pet-{}-{:x}",
            crate::types::now_ms(),
            STREAM_SEQ.fetch_add(1, Ordering::Relaxed),
        );
        let open = serde_json::json!({
            "type": "open",
            "streamId": stream_id,
            "endpoint": REMOTE_EVENT_STREAM_ENDPOINT,
            "payload": { "args": {} },
        });
        stream.send(Message::Text(open.to_string())).await?;

        while let Some(msg_result) = stream.next().await {
            let msg = msg_result?;
            match msg {
                tokio_tungstenite::tungstenite::Message::Text(text) => match parse_frame(&text) {
                    Some(StreamFrame::Item(value)) => on_frame(value),
                    Some(StreamFrame::Terminal) => {
                        tracing::info!("WebSocket {} 事件流终止，准备重连", self.url);
                        break;
                    }
                    None => {}
                },
                tokio_tungstenite::tungstenite::Message::Close(_) => {
                    tracing::info!("WebSocket {} 收到关闭帧", self.url);
                    break;
                }
                tokio_tungstenite::tungstenite::Message::Ping(_)
                | tokio_tungstenite::tungstenite::Message::Pong(_) => {
                    // tungstenite 自动处理 Ping/Pong
                }
                tokio_tungstenite::tungstenite::Message::Binary(_) => {
                    // 忽略二进制消息
                }
                _ => {}
            }
        }

        anyhow::bail!("websocket closed");
    }
}

/// 解析 WebSocket 文本帧：逻辑流帧 → 分类
///
/// - `{type:'item', streamId, value}` → `StreamFrame::Item(value)`
/// - `{type:'end'}` / `{type:'error', streamId, error}` → `StreamFrame::Terminal`
/// - 非 JSON 或无关帧 → None
pub fn parse_frame(text: &str) -> Option<StreamFrame> {
    let frame: serde_json::Value = serde_json::from_str(text).ok()?;
    match frame.get("type").and_then(|t| t.as_str())? {
        "item" => Some(StreamFrame::Item(frame.get("value")?.clone())),
        "end" | "error" => Some(StreamFrame::Terminal),
        _ => None,
    }
}

/// 便捷封装：启动一个事件任务，返回一个 Future（spawn 用）
#[allow(clippy::manual_async_fn)]
pub fn spawn_event_task<F, G>(
    connector: std::sync::Arc<SseConnector>,
    on_frame: F,
    on_reconnect: Option<G>,
    cancel: CancellationToken,
) -> impl Future<Output = ()>
where
    F: Fn(serde_json::Value) + Send + Sync + 'static,
    G: Fn() + Send + Sync + 'static,
{
    async move { connector.run(on_frame, on_reconnect, cancel).await }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_frame_extracts_item_value() {
        let text = r#"{"type":"item","streamId":"s1","value":{"type":"emit","event":"api-session/status","args":["s1",true]}}"#;
        match parse_frame(text) {
            Some(StreamFrame::Item(value)) => {
                assert_eq!(value["type"], "emit");
                assert_eq!(value["event"], "api-session/status");
                assert_eq!(value["args"][0], "s1");
                assert_eq!(value["args"][1], true);
            }
            other => panic!("应为 item 帧，实际 {other:?}"),
        }
    }

    #[test]
    fn parse_frame_ready_item() {
        let text = r#"{"type":"item","streamId":"s1","value":{"type":"ready","clientId":"c1","host":{"home":"/home/u"}}}"#;
        match parse_frame(text) {
            Some(StreamFrame::Item(value)) => {
                assert_eq!(value["type"], "ready");
                assert_eq!(value["clientId"], "c1");
            }
            other => panic!("应为 item 帧，实际 {other:?}"),
        }
    }

    #[test]
    fn parse_frame_end_and_error_are_terminal() {
        assert_eq!(
            parse_frame(r#"{"type":"end","streamId":"s1"}"#),
            Some(StreamFrame::Terminal)
        );
        assert_eq!(
            parse_frame(
                r#"{"type":"error","streamId":"s1","error":{"code":"internal","message":"boom","details":{}}}"#
            ),
            Some(StreamFrame::Terminal)
        );
    }

    #[test]
    fn parse_frame_unknown_type_ignored() {
        assert!(parse_frame(r#"{"type":"ping"}"#).is_none());
        assert!(parse_frame(r#"{"type":"open","streamId":"s1"}"#).is_none());
    }

    #[test]
    fn parse_frame_item_without_value_is_none() {
        assert!(parse_frame(r#"{"type":"item","streamId":"s1"}"#).is_none());
    }

    #[test]
    fn parse_frame_malformed_returns_none() {
        assert!(parse_frame("not json").is_none());
        assert!(parse_frame("").is_none());
    }
}
