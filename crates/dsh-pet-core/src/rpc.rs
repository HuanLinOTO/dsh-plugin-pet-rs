//! DSH JSON-RPC 客户端。
//!
//! DSH v0.1.2-alpha.1 起所有 /api 请求需要浏览器会话鉴权（一次性启动 token 换
//! `dsh-auth-*` cookie），unary RPC 挂在 `POST /api/<namespace>/<method>`，
//! 信封 payload 必须恰好含一个 `args` 对象字段。

use anyhow::{bail, Result};
use serde_json::json;

use crate::types::{RpcResponse, SessionItem};

pub struct RpcClient {
    base_url: String,
    http: reqwest::Client,
    cookie: Option<String>,
}

impl RpcClient {
    pub fn new(base_url: String, http: reqwest::Client) -> Self {
        Self {
            base_url,
            http,
            cookie: None,
        }
    }

    /// 附加会话 cookie（`exchange_token` 的产物）
    pub fn with_cookie(mut self, cookie: Option<String>) -> Self {
        self.cookie = cookie;
        self
    }

    /// 用一次性启动 token 换取浏览器会话 cookie。
    ///
    /// `dsh web` 启动 URL 中 `?token=` 的值在根路径触发一次性交换：
    /// 服务端 303 + `Set-Cookie: dsh-auth-*`，取 `name=value` 对作为后续请求的 Cookie 头。
    pub async fn exchange_token(&self, token: &str) -> Result<String> {
        // 一次性交换客户端：禁用重定向，直接取 303 的 Set-Cookie
        let no_redirect = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let resp = no_redirect
            .get(format!("{}/", self.base_url))
            .query(&[("token", token)])
            .send()
            .await?;
        if !resp.status().is_redirection() {
            bail!("HTTP {}（token 无效或已失效）", resp.status());
        }
        let set_cookie = resp
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|c| c.starts_with("dsh-auth-"))
            .ok_or_else(|| anyhow::anyhow!("响应中没有 dsh-auth cookie"))?;
        let pair = set_cookie.split(';').next().unwrap_or_default().trim();
        if pair.is_empty() {
            bail!("dsh-auth cookie 为空");
        }
        Ok(pair.to_string())
    }

    /// POST 一个 unary RPC（信封 method 必须与 URL 端点一致），返回 result 字段
    async fn rpc(&self, endpoint: &str, args: serde_json::Value) -> Result<serde_json::Value> {
        let rpc_id = format!("pet-{}-{:x}", crate::types::now_ms(), rand::random::<u32>());
        let body = json!({
            "type": "client-request",
            "rpcId": rpc_id,
            "method": endpoint,
            "payload": { "args": args },
        });
        let mut req = self
            .http
            .post(format!("{}/api/{}", self.base_url, endpoint))
            .header("content-type", "application/json")
            .json(&body);
        if let Some(cookie) = &self.cookie {
            req = req.header(reqwest::header::COOKIE, cookie);
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            bail!("HTTP {}", resp.status());
        }
        let rpc_resp: RpcResponse = resp.json().await?;
        if !rpc_resp.result.ok {
            bail!(
                "{}",
                rpc_resp
                    .result
                    .error
                    .map(|e| e.message)
                    .unwrap_or_else(|| "rpc error".into())
            );
        }
        Ok(rpc_resp.result.value.unwrap_or(json!({})))
    }

    /// 调用 session/list，返回当前所有会话
    pub async fn session_list(&self) -> Result<Vec<SessionItem>> {
        let value = self.rpc("session/list", json!({ "request": {} })).await?;
        let items = value
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let sessions: Vec<SessionItem> = items
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect();
        Ok(sessions)
    }

    /// 对 waterfall 事件回执 `{kind:'next'}`（透传给链上下一个应答者）。
    ///
    /// 事件客户端收到 waterfall 后必须回执，否则宿主 waterfall 链会一直等待本客户端。
    pub async fn event_next(&self, client_id: &str, event_id: &str) -> Result<()> {
        self.rpc(
            "$events/result",
            json!({
                "clientId": client_id,
                "eventId": event_id,
                "outcome": { "kind": "next" },
            }),
        )
        .await?;
        Ok(())
    }
}
