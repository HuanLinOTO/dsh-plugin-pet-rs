//! 状态机快照黄金测试 — 对应 spec 7.1 / 7.3
//! 覆盖 offline / idle / working / done / attention 五态 + TTL 过期 + 优先级

use dsh_pet_core::{Mode, PetState, StateEvent};
use serde_json::json;

fn mock_session(id: &str, title: &str, running: bool) -> dsh_pet_core::SessionItem {
    serde_json::from_value(json!({
        "sessionId": id,
        "running": running,
        "projections": { "values": { "title": title } }
    }))
    .unwrap()
}

#[test]
fn offline_state() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![],
        ok: false,
        error: Some("connection refused".into()),
    });
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Offline);
    assert_eq!(snap.bubble.title, "连不上 DSH 😢");
    assert!(snap.bubble.body.contains("connection refused"));
}

#[test]
fn idle_state() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![],
        ok: true,
        error: None,
    });
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Idle);
    assert_eq!(snap.bubble.title, "休息中 💤");
    assert_eq!(snap.bubble.body, "没有运行中的任务");
}

#[test]
fn working_state() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "调研中", true)],
        ok: true,
        error: None,
    });
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Working);
    assert_eq!(snap.running.len(), 1);
    assert!(snap.bubble.title.contains("1 个会话"));
    assert!(snap.bubble.body.contains("「调研中」"));
}

#[test]
fn running_to_done_transition() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    assert_eq!(state.build_snapshot().mode, Mode::Working);
    // 翻转为 idle → 进入 done
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", false)],
        ok: true,
        error: None,
    });
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Done);
    assert_eq!(snap.done.len(), 1);
    assert!(snap.bubble.body.contains("「任务A」"));
}

#[test]
fn attention_over_working() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "waterfall",
        "event": "approval/request",
        "eventId": "a1",
        "agentId": "s1",
        "request": { "toolName": "bash", "reason": "执行命令" },
    })));
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Attention); // attention 优先级 > working
    assert_eq!(snap.attention.len(), 1);
    assert!(snap.bubble.body.contains("bash"));
}

#[test]
fn question_added_and_cancelled() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "waterfall",
        "event": "user-questions/request",
        "eventId": "q1",
        "agentId": "s1",
        "request": { "questions": [{ "question": "选哪个方案？" }] },
    })));
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Attention);
    assert_eq!(snap.attention.len(), 1);
    assert!(snap.bubble.body.contains("选哪个方案？"));
    // 取消（cancel 帧）后回到 working
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "cancel",
        "eventId": "q1",
    })));
    assert_eq!(state.build_snapshot().mode, Mode::Working);
}

#[test]
fn approval_cancelled_returns_to_working() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "waterfall",
        "event": "approval/request",
        "eventId": "a1",
        "agentId": "s1",
        "request": { "toolName": "bash" },
    })));
    assert_eq!(state.build_snapshot().mode, Mode::Attention);
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "cancel",
        "eventId": "a1",
    })));
    assert_eq!(state.build_snapshot().mode, Mode::Working);
}

#[test]
fn ready_and_unknown_events_are_ignored() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![],
        ok: true,
        error: None,
    });
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "ready",
        "clientId": "c1",
        "host": { "home": "/home/u" },
    })));
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "emit",
        "event": "commands/change",
        "args": [],
    })));
    assert_eq!(state.build_snapshot().mode, Mode::Idle);
}

#[test]
fn session_status_flip_marks_done_and_clears_pending() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "waterfall",
        "event": "approval/request",
        "eventId": "a1",
        "agentId": "s1",
        "request": { "toolName": "bash" },
    })));
    assert_eq!(state.build_snapshot().mode, Mode::Attention);
    // 实时推送：会话结束 → 清残留审批 + 标记 done
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "emit",
        "event": "api-session/status",
        "args": ["s1", false],
    })));
    let snap = state.build_snapshot();
    assert_eq!(snap.mode, Mode::Done);
    assert_eq!(snap.attention.len(), 0); // 审批被清除
    assert_eq!(snap.done.len(), 1);
}

#[test]
fn session_status_flip_sets_done_sound_pending() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s1", "任务A", true)],
        ok: true,
        error: None,
    });
    assert!(!state.done_sound_pending);
    state.apply(StateEvent::RemoteEvent(json!({
        "type": "emit",
        "event": "api-session/status",
        "args": ["s1", false],
    })));
    assert!(state.done_sound_pending);
}

#[test]
fn done_window_expiry() {
    let mut state = PetState::new();
    // 手动注入一个 130s 前完成的会话
    let old = dsh_pet_core::now_ms() - 130_000;
    state.done.insert(
        "s1".into(),
        dsh_pet_core::DoneEntry {
            session_id: "s1".into(),
            title: "旧任务".into(),
            at: old,
        },
    );
    state.apply(StateEvent::Tick);
    assert!(state.done.is_empty()); // 120s 窗口已过
}

#[test]
fn pending_ttl_expiry() {
    let mut state = PetState::new();
    let old = dsh_pet_core::now_ms() - 31 * 60 * 1000;
    state.pending_approvals.insert(
        "a1".into(),
        dsh_pet_core::Approval {
            approval_id: "a1".into(),
            session_id: "s1".into(),
            tool_name: "bash".into(),
            reason: "".into(),
            requested_at: old,
        },
    );
    state.apply(StateEvent::Tick);
    assert!(state.pending_approvals.is_empty());
}

#[test]
fn disappeared_session_is_removed() {
    let mut state = PetState::new();
    state.apply(StateEvent::Poll {
        sessions: vec![
            mock_session("s1", "A", false),
            mock_session("s2", "B", false),
        ],
        ok: true,
        error: None,
    });
    assert_eq!(state.sessions.len(), 2);
    // s1 消失
    state.apply(StateEvent::Poll {
        sessions: vec![mock_session("s2", "B", false)],
        ok: true,
        error: None,
    });
    assert_eq!(state.sessions.len(), 1);
    assert!(state.sessions.contains_key("s2"));
}
