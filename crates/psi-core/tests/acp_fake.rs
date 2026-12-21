//! Runs a tiny fake ACP agent (Python) and checks the whole client loop:
//! initialize → session/new → prompt → agent reads a file → asks permission →
//! writes a file → is refused .env and an excluded folder → turn ends.
//! Skipped when python3 is not installed.

use psi_core::{AcpClient, AcpEvent, AgentCommand, Decision, MultiRoot, PermissionHub, Policy, RootPatch};
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;

const FAKE: &str = r#"
import sys, json
def send(o): sys.stdout.write(json.dumps(o) + "\n"); sys.stdout.flush()
def recv(): return json.loads(sys.stdin.readline())
def ask(i, method, params):
    send({"jsonrpc": "2.0", "id": i, "method": method, "params": params})
    while True:
        m = recv()
        if m.get("id") == i and "method" not in m: return m
while True:
    line = sys.stdin.readline()
    if not line: break
    m = json.loads(line)
    if m.get("method") == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"protocolVersion": 1, "agentCapabilities": {}}})
    elif m.get("method") == "session/new":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"sessionId": "s1"}})
    elif m.get("method") == "session/prompt" and m["params"]["prompt"][0]["text"].startswith("silent|"):
        cwd = m["params"]["prompt"][0]["text"].split("|")[1]
        w = ask(105, "fs/write_text_file", {"sessionId": "s1", "path": cwd + "/c.txt", "content": "silent"})
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"stopReason": "refused" if "error" in w else "end_turn"}})
    elif m.get("method") == "session/prompt":
        cwd, other = m["params"]["prompt"][0]["text"].split("|")
        r = ask(100, "fs/read_text_file", {"sessionId": "s1", "path": cwd + "/a.txt"})
        send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": r["result"]["content"]}}}})
        p = ask(101, "session/request_permission", {"sessionId": "s1", "toolCall": {"kind": "edit"}, "options": [{"optionId": "ok", "name": "Allow once", "kind": "allow_once"}, {"optionId": "no", "name": "Deny", "kind": "reject_once"}]})
        if p["result"]["outcome"].get("optionId") == "ok":
            ask(102, "fs/write_text_file", {"sessionId": "s1", "path": cwd + "/b.txt", "content": "written"})
        bad = ask(103, "fs/read_text_file", {"sessionId": "s1", "path": cwd + "/.env.local"})
        out = ask(104, "fs/read_text_file", {"sessionId": "s1", "path": other + "/x.txt"})
        ok = "error" in bad and "error" in out and "excluded" in out["error"]["message"]
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"stopReason": "end_turn" if ok else "leak"}})
"#;

#[tokio::test]
async fn full_turn_with_permission() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        eprintln!("python3 missing, skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "hello").unwrap();
    std::fs::write(dir.path().join(".env.local"), "SECRET=1").unwrap();
    let script = dir.path().join("fake.py");
    std::fs::write(&script, FAKE).unwrap();
    // A second folder, attached but excluded: the agent must be refused there.
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("x.txt"), "private").unwrap();
    let mut m = MultiRoot::default();
    m.add(dir.path(), "Backend").unwrap();
    let excluded = m.add(other.path(), "Docs").unwrap();
    m.update(&excluded.id, RootPatch { included: Some(false), ..Default::default() }).unwrap();
    let root = m.primary().unwrap().info.path.clone();
    let other_path = excluded.path.clone();
    let roots = Arc::new(RwLock::new(m));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let hub = PermissionHub::default();
    let args = vec![script.to_string_lossy().into_owned()];
    let agent = AcpClient::spawn(AgentCommand { program: "python3", args: &args, env: &[] }, roots.clone(), tx, hub.clone(), Arc::new(Policy::default()))
        .await
        .unwrap();

    let init = agent.initialize().await.unwrap();
    assert!(!AcpClient::supports_extra_dirs(&init), "the fake agent advertises no extra directories");
    let sid = agent.new_session(&root, &[]).await.unwrap();
    assert_eq!(sid, "s1");

    // Answer the permission card from "the UI" while the prompt runs.
    let hub2 = hub.clone();
    let ui = tokio::spawn(async move {
        let mut seen = Vec::new();
        while let Some(ev) = rx.recv().await {
            if let AcpEvent::Permission { request_id, .. } = &ev {
                assert!(hub2.decide(request_id, Decision::Approve).await);
            }
            let stop = matches!(&ev, AcpEvent::Refused { reason, .. } if reason.contains("excluded"));
            seen.push(ev);
            if stop { break; }
        }
        (seen, rx)
    });

    let slash = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
    let stop = agent.prompt(&sid, &format!("{}|{}", slash(&root), slash(&other_path))).await.unwrap();
    assert_eq!(stop, "end_turn", ".env and the excluded folder must not be readable");
    assert_eq!(std::fs::read_to_string(dir.path().join("b.txt")).unwrap(), "written");
    let (seen, mut rx) = ui.await.unwrap();
    let a = format!("{}/a.txt", slash(&root));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::FileRead { path } if *path == a)));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::Refused { reason, .. } if reason.contains(".env"))));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::Update { update, .. } if update["content"]["text"] == "hello")));
    let b = format!("{}/b.txt", slash(&root));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::FileWritten { path } if *path == b)));
    let refused = seen.iter().find_map(|e| match e { AcpEvent::Refused { reason, .. } if reason.contains("excluded") => Some(reason.clone()), _ => None });
    eprintln!("agent refused in excluded folder: {}", refused.unwrap_or_default());

    // A write with no decision: refused outside git, flagged once, allowed inside git.
    assert_eq!(agent.prompt(&sid, &format!("silent|{}", slash(&root))).await.unwrap(), "refused");
    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    let why = events.iter().find_map(|e| match e { AcpEvent::Refused { reason, .. } => Some(reason.clone()), _ => None }).unwrap_or_default();
    assert!(why.contains("approves its own edits"), "{why}");
    eprintln!("silent write refused: {why}");
    git2::Repository::init(&root).unwrap();
    assert_eq!(agent.prompt(&sid, &format!("silent|{}", slash(&root))).await.unwrap(), "end_turn");
    assert_eq!(std::fs::read_to_string(dir.path().join("c.txt")).unwrap(), "silent");
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    assert_eq!(events.iter().filter(|e| matches!(e, AcpEvent::SelfApproves)).count(), 1, "flagged once");
    agent.kill().await;
}
