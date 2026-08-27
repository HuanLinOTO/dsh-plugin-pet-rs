//! 状态聚合器：消费 StateEvent，维护内部状态，构建渲染快照。
//!
//! 对应 main.js 中 pollSessions / handleFrame / handleHostFrame / buildSnapshot 的逻辑。

use std::collections::HashMap;

use crate::i18n::{t, tr};
use crate::types::*;

/// 完成待查看条目的保留时长（2 分钟）
pub const DONE_WINDOW_MS: u64 = 120_000;
/// 待决审批/提问的 TTL（30 分钟）
pub const PENDING_TTL_MS: u64 = 30 * 60 * 1000;

pub struct PetState {
    pub mode: Mode,
    pub connected: bool,
    pub last_error: Option<String>,
    pub sessions: HashMap<String, Session>,
    pub pending_approvals: HashMap<String, Approval>,
    pub pending_questions: HashMap<String, Question>,
    pub done: HashMap<String, DoneEntry>,
    /// 排队计数（v0.1.2-alpha.1 起 session/queue 事件不再转发，恒为 0；字段保留兼容 UI 快照）
    pub queued_count: usize,
    /// 上一帧的 mode，用于变化时打日志
    last_emitted_mode: Option<Mode>,
    /// 触发"完成音"播放的信号（main.js L231-236：turn/end completed）
    /// true 表示有未消费的 done 音信号
    pub done_sound_pending: bool,
}

impl Default for PetState {
    fn default() -> Self {
        Self::new()
    }
}

impl PetState {
    pub fn new() -> Self {
        Self {
            mode: Mode::Starting,
            connected: false,
            last_error: None,
            sessions: HashMap::new(),
            pending_approvals: HashMap::new(),
            pending_questions: HashMap::new(),
            done: HashMap::new(),
            queued_count: 0,
            last_emitted_mode: None,
            done_sound_pending: false,
        }
    }

    /// 消费一个事件，更新内部状态。对应 main.js 中 pollSessions / handleFrame / handleHostFrame 的逻辑。
    pub fn apply(&mut self, event: StateEvent) {
        match event {
            StateEvent::Poll {
                sessions,
                ok,
                error,
            } => self.apply_poll(sessions, ok, error),
            StateEvent::RemoteEvent(frame) => self.apply_remote_event(frame),
            StateEvent::Tick => self.expire_ttl(),
        }
    }

    fn apply_poll(&mut self, items: Vec<SessionItem>, ok: bool, error: Option<String>) {
        if !ok {
            self.connected = false;
            self.last_error = error;
            return;
        }
        self.connected = true;
        self.last_error = None;

        let now = now_ms();
        // 先收集所有 session_id（owned），避免后续 for 循环 move items 时借用冲突
        let seen: std::collections::HashSet<String> =
            items.iter().map(|s| s.session_id.clone()).collect();

        for s in items {
            let title = s
                .projections
                .as_ref()
                .and_then(|p| p.values.as_ref())
                .and_then(|v| v.title.clone())
                .unwrap_or_else(|| t("session.unnamed").to_string());
            let todos = s.projections.and_then(|p| p.values).and_then(|v| v.todos);
            let was_running = self
                .sessions
                .get(&s.session_id)
                .map(|p| p.running)
                .unwrap_or(false);
            let cur = Session {
                id: s.session_id.clone(),
                title: title.clone(),
                running: s.running,
                todos,
            };
            self.sessions.insert(s.session_id.clone(), cur);
            // running true → false：标记完成待查看
            if was_running && !s.running {
                self.done.insert(
                    s.session_id.clone(),
                    DoneEntry {
                        session_id: s.session_id,
                        title,
                        at: now,
                    },
                );
            }
        }

        // 清除已消失的会话
        self.sessions.retain(|id, _| seen.contains(id));
        // 过期完成的会话（超过 2 分钟窗口）
        self.done.retain(|_, d| now - d.at < DONE_WINDOW_MS);
    }

    /// 消费一个 /api/remote.mux 事件流 item 载荷（ready/emit/waterfall/cancel）。
    ///
    /// 事件名对照（DSH v0.1.1-rc.1 → v0.1.2-alpha.1）：
    /// - `host/session-status`（host WS 帧）→ emit `api-session/status`（args=[sessionId, running]）
    /// - `approval/requested` / `approval/resolved`（mux WS 帧）→ waterfall `approval/request` + `cancel`
    /// - `question/requested` / `question/resolved`（mux WS 帧）→ waterfall `user-questions/request` + `cancel`
    /// - `session/queue`、`session/event`(turn/end) 无对应转发事件（排队计数恒 0；完成音改由运行翻转触发）
    fn apply_remote_event(&mut self, p: serde_json::Value) {
        let frame_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
        match frame_type {
            "emit" => {
                let event = p.get("event").and_then(|e| e.as_str()).unwrap_or("");
                if event == "api-session/status" {
                    if let (Some(session_id), Some(running)) = (
                        p.pointer("/args/0").and_then(|v| v.as_str()),
                        p.pointer("/args/1").and_then(|v| v.as_bool()),
                    ) {
                        self.apply_session_status(session_id, running);
                    }
                }
            }
            // waterfall（审批/提问）：state 只记录展示；回执 next 由网络任务负责
            "waterfall" => {
                let event = p.get("event").and_then(|e| e.as_str()).unwrap_or("");
                let event_id = p.get("eventId").and_then(|v| v.as_str()).unwrap_or("");
                let session_id = p.get("agentId").and_then(|v| v.as_str()).unwrap_or("");
                if event_id.is_empty() {
                    return;
                }
                match event {
                    "approval/request" => {
                        self.pending_approvals.insert(
                            event_id.to_string(),
                            Approval {
                                approval_id: event_id.to_string(),
                                session_id: session_id.to_string(),
                                tool_name: p
                                    .pointer("/request/toolName")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                reason: p
                                    .pointer("/request/reason")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                requested_at: now_ms(),
                            },
                        );
                    }
                    "user-questions/request" => {
                        self.pending_questions.insert(
                            event_id.to_string(),
                            Question {
                                question_rpc_id: event_id.to_string(),
                                session_id: session_id.to_string(),
                                text: p
                                    .pointer("/request/questions/0/question")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                requested_at: now_ms(),
                            },
                        );
                    }
                    _ => {}
                }
            }
            // waterfall 取消（审批被别处决定 / 提问被关闭）→ 移除待决项
            "cancel" => {
                if let Some(event_id) = p.get("eventId").and_then(|v| v.as_str()) {
                    self.pending_approvals.remove(event_id);
                    self.pending_questions.remove(event_id);
                }
            }
            _ => {}
        }
    }

    /// 会话运行状态翻转：标记完成待查看、触发完成音信号、清除该会话残留待决项。
    fn apply_session_status(&mut self, session_id: &str, running: bool) {
        if let Some(cur) = self.sessions.get_mut(session_id) {
            let was_running = cur.running;
            cur.running = running;
            if was_running && !running {
                self.done.insert(
                    session_id.to_string(),
                    DoneEntry {
                        session_id: session_id.to_string(),
                        title: cur.title.clone(),
                        at: now_ms(),
                    },
                );
                // 完成音信号：旧版由 turn/end completed 会话事件触发，
                // 该事件不再转发；以运行状态下降沿代替。
                self.done_sound_pending = true;
            }
        }
        // 会话结束：清除残留待决项（cancel 事件可能未送达，避免跨会话残留）
        if !running {
            self.pending_approvals
                .retain(|_, a| a.session_id != session_id);
            self.pending_questions
                .retain(|_, q| q.session_id != session_id);
        }
    }

    fn expire_ttl(&mut self) {
        let now = now_ms();
        self.done.retain(|_, d| now - d.at < DONE_WINDOW_MS);
        self.pending_approvals
            .retain(|_, a| now - a.requested_at < PENDING_TTL_MS);
        self.pending_questions
            .retain(|_, q| now - q.requested_at < PENDING_TTL_MS);
    }

    /// 构建渲染快照。1:1 对应 main.js buildSnapshot()。
    pub fn build_snapshot(&mut self) -> Snapshot {
        let running: Vec<SessionRef> = self
            .sessions
            .values()
            .filter(|s| s.running)
            .map(|s| SessionRef {
                session_id: s.id.clone(),
                title: s.title.clone(),
            })
            .collect();

        let mut attention = Vec::new();
        for a in self.pending_approvals.values() {
            attention.push(AttentionItem {
                kind: AttentionKind::Approval,
                session_id: a.session_id.clone(),
                text: tr(
                    "bubble.attention.approval",
                    &[
                        ("session", &self.session_title(&a.session_id)),
                        ("tool", &a.tool_name),
                    ],
                ),
            });
        }
        for q in self.pending_questions.values() {
            attention.push(AttentionItem {
                kind: AttentionKind::Question,
                session_id: q.session_id.clone(),
                text: tr(
                    "bubble.attention.question",
                    &[
                        ("session", &self.session_title(&q.session_id)),
                        ("question", &q.text),
                    ],
                ),
            });
        }

        let done_list: Vec<DoneRef> = self
            .done
            .values()
            .map(|d| DoneRef {
                session_id: d.session_id.clone(),
                title: d.title.clone(),
            })
            .collect();

        let (mode, title, body) = if !self.connected {
            (
                Mode::Offline,
                t("bubble.offline.title").to_string(),
                match &self.last_error {
                    Some(e) => tr("bubble.offline.error", &[("error", e)]),
                    None => t("bubble.offline.retry").to_string(),
                },
            )
        } else if !attention.is_empty() {
            (
                Mode::Attention,
                tr(
                    "bubble.attention.title",
                    &[("count", &attention.len().to_string())],
                ),
                attention
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        tr(
                            "bubble.list.item",
                            &[("n", &(i + 1).to_string()), ("text", &a.text)],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        } else if !running.is_empty() {
            let lines: Vec<String> = self
                .sessions
                .values()
                .filter(|s| s.running)
                .enumerate()
                .map(|(i, s)| {
                    tr(
                        "bubble.session.item",
                        &[("n", &(i + 1).to_string()), ("title", &s.title)],
                    )
                })
                .collect();
            let mut body = lines.join("\n");
            if !done_list.is_empty() {
                body.push_str(&format!(
                    "\n—\n{}",
                    tr(
                        "bubble.working.more_done",
                        &[("count", &done_list.len().to_string())]
                    )
                ));
            }
            (
                Mode::Working,
                tr(
                    "bubble.working.title",
                    &[("count", &running.len().to_string())],
                ),
                body,
            )
        } else if !done_list.is_empty() {
            (
                Mode::Done,
                t("bubble.done.title").to_string(),
                done_list
                    .iter()
                    .enumerate()
                    .map(|(i, d)| {
                        tr(
                            "bubble.session.item",
                            &[("n", &(i + 1).to_string()), ("title", &d.title)],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        } else {
            (
                Mode::Idle,
                t("bubble.idle.title").to_string(),
                t("bubble.idle.body").to_string(),
            )
        };

        self.mode = mode;
        if self.last_emitted_mode != Some(mode) {
            tracing::info!(
                "state={} running={} approvals={} questions={} done={}",
                mode.as_str(),
                running.len(),
                self.pending_approvals.len(),
                self.pending_questions.len(),
                done_list.len()
            );
            self.last_emitted_mode = Some(mode);
        }

        Snapshot {
            mode,
            bubble: Bubble { title, body },
            running,
            attention,
            done: done_list,
            queued: self.queued_count,
        }
    }

    fn session_title(&self, id: &str) -> String {
        self.sessions
            .get(id)
            .map(|s| s.title.clone())
            .unwrap_or_else(|| t("session.placeholder").to_string())
    }
}
