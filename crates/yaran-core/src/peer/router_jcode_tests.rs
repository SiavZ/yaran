//! jcode routing: a jcode agent gets AMQ by default and Claude Peers only when
//! asked, shared workspace or not, and only the claude-peers server jcode runs
//! for that session receives.

use super::tests::peer;
use super::*;
use crate::peer::test_support::session;
use std::fs;
use tempfile::tempdir;

/// Observed live (1.12.2026): jcode logged the hub's Claude Peers push to an
/// idle lane and then dropped it, with no error, while `yaran peer send`
/// reported success; 50 minutes of dispatches were lost. AMQ keeps the message.
#[test]
fn jcode_targets_get_amq_by_default_and_claude_peers_only_when_asked() {
    let dir = tempdir().unwrap();
    let mut sender = SenderContext {
        handle: "sender".to_string(),
        session: Some(session("s1", "claude", "sender", dir.path())),
    };
    sender.session.as_mut().unwrap().shared_workspace = true;
    let mut target = PeerTarget {
        handle: "target".to_string(),
        session: Some(session("s2", "jcode", "target", dir.path())),
    };
    for shared in [false, true] {
        target.session.as_mut().unwrap().shared_workspace = shared;
        assert_eq!(
            choose_transport(TransportPreference::Auto, &sender, &target).unwrap(),
            ChosenTransport::Amq
        );
        assert_eq!(
            choose_transport(TransportPreference::ClaudePeers, &sender, &target).unwrap(),
            ChosenTransport::ClaudePeers
        );
    }
    target.session.as_mut().unwrap().provider = "codex".to_string();
    assert_eq!(
        choose_transport(TransportPreference::Auto, &sender, &target).unwrap(),
        ChosenTransport::Amq
    );
}

/// Older jcode ran one claude-peers server for the whole daemon and dropped
/// every push, so only a registration jcode marks per session is reachable.
/// Observed live: the `claude` backends a jcode daemon spawns inherit the
/// daemon's `YARAN_SESSION_ID` and register too; naming the agent is not enough.
#[test]
fn a_jcode_target_takes_only_its_marked_registration() {
    let dir = tempdir().unwrap();
    let wt = dir.path().join("worktree");
    fs::create_dir_all(&wt).unwrap();
    let target = session("s1", "jcode", "feature", &wt);
    let mut marked = Command::new(std::env::current_exe().unwrap())
        .args([
            "peer::router::tests::env_probe_helper",
            "--exact",
            "--test-threads=1",
        ])
        .env("YARAN_ENV_PROBE_SLEEP", "1")
        .env("YARAN_SESSION_ID", "")
        .env("JCODE_MCP_CHANNEL_SESSION", "session_fox_1")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut phantom = Command::new(std::env::current_exe().unwrap())
        .args(["peer::router::tests::env_probe_helper", "--exact"])
        .env("YARAN_ENV_PROBE_SLEEP", "1")
        .env("YARAN_SESSION_ID", "s1")
        .env_remove("JCODE_MCP_CHANNEL_SESSION")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // A jcode that passes its client's agent (SiavZ/jcode#11) names it.
    let mut named = Command::new(std::env::current_exe().unwrap())
        .args(["peer::router::tests::env_probe_helper", "--exact"])
        .env("YARAN_ENV_PROBE_SLEEP", "1")
        .env("YARAN_SESSION_ID", "s1")
        .env("JCODE_MCP_CHANNEL_SESSION", "session_owl_2")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let processes = ProcessTable::snapshot(None);
    let legacy = peer("legacy", &wt, std::process::id(), "2026-11-18T10:00:00Z");
    let backend = peer("backend", &wt, phantom.id(), "2026-11-18T11:00:00Z");
    let current = peer("current", &wt, marked.id(), "2026-11-18T09:00:00Z");

    let second = peer("second", &wt, marked.id(), "2026-11-18T08:00:00Z");

    let picked = reachable_claude_peer(
        &target,
        &[legacy.clone(), backend, current.clone()],
        &processes,
    );
    let unmarked = reachable_claude_peer(&target, &[legacy], &processes);
    // Two jcode sessions in one directory cannot be told apart.
    let ambiguous = reachable_claude_peer(&target, &[current.clone(), second.clone()], &processes);
    // ...unless one of them names the agent.
    let owns = peer("owns", &wt, named.id(), "2026-11-18T07:00:00Z");
    let identified = reachable_claude_peer(&target, &[current.clone(), second, owns], &processes);
    // A jcode sender never signs as its registration: the reply would be pushed
    // to jcode and dropped, so it gets the `yaran peer send` hint instead.
    let jcode_sender = SenderContext {
        handle: "feature".to_string(),
        session: Some(target.clone()),
    };
    let (from_id, message) = claude_peers_sender(&jcode_sender, &[current], "hi", &processes);
    for child in [&mut marked, &mut phantom, &mut named] {
        let _ = child.kill();
        let _ = child.wait();
    }

    assert_eq!(picked, Ok("current".to_string()));
    assert_eq!(unmarked, Err(Unreachable::Unregistered));
    assert_eq!(ambiguous, Err(Unreachable::Ambiguous));
    assert_eq!(identified, Ok("owns".to_string()));
    assert_eq!(from_id, "feature");
    assert!(message.contains("yaran peer send feature"));
}
