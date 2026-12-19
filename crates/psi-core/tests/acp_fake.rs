//! Runs a tiny fake ACP agent (Python) and checks the whole client loop:
//! initialize → session/new → prompt → agent reads a file → asks permission →
//! writes a file → turn ends. Skipped when python3 is not installed.

use psi_core::{AcpClient, AcpEvent, AgentCommand, PermissionHub, Policy, Workspace};
use std::sync::Arc;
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
    elif m.get("method") == "session/prompt":
        cwd = m["params"]["prompt"][0]["text"]
        r = ask(100, "fs/read_text_file", {"sessionId": "s1", "path": cwd + "/a.txt"})
        send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": r["result"]["content"]}}}})
        p = ask(101, "session/request_permission", {"sessionId": "s1", "toolCall": {"kind": "edit"}, "options": [{"optionId": "ok", "name": "Allow once", "kind": "allow_once"}, {"optionId": "no", "name": "Deny", "kind": "reject_once"}]})
        if p["result"]["outcome"].get("optionId") == "ok":
            ask(102, "fs/write_text_file", {"sessionId": "s1", "path": cwd + "/b.txt", "content": "written"})
        bad = ask(103, "fs/read_text_file", {"sessionId": "s1", "path": cwd + "/.env.local"})
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"stopReason": "end_turn" if "error" in bad else "leak"}})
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
    let ws = Workspace::open(dir.path()).unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let hub = PermissionHub::default();
    let args = vec![script.to_string_lossy().into_owned()];
    let agent = AcpClient::spawn(AgentCommand { program: "python3", args: &args, env: &[] }, ws.clone(), tx, hub.clone(), Arc::new(Policy::default()))
        .await
        .unwrap();

    agent.initialize().await.unwrap();
    let sid = agent.new_session(ws.root()).await.unwrap();
    assert_eq!(sid, "s1");

    // Answer the permission card from "the UI" while the prompt runs.
    let hub2 = hub.clone();
    let ui = tokio::spawn(async move {
        let mut seen = Vec::new();
        while let Some(ev) = rx.recv().await {
            if let AcpEvent::Permission { request_id, .. } = &ev {
                assert!(hub2.answer(request_id, Some("ok".into())).await);
            }
            let stop = matches!(ev, AcpEvent::Refused { .. });
            seen.push(ev);
            if stop { break; }
        }
        seen
    });

    let stop = agent.prompt(&sid, &ws.root().to_string_lossy()).await.unwrap();
    assert_eq!(stop, "end_turn", ".env must not be readable");
    assert_eq!(std::fs::read_to_string(dir.path().join("b.txt")).unwrap(), "written");
    let seen = ui.await.unwrap();
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::FileRead { path } if path == "a.txt")));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::Update { update, .. } if update["content"]["text"] == "hello")));
    assert!(seen.iter().any(|e| matches!(e, AcpEvent::FileWritten { path } if path == "b.txt")));
    agent.kill().await;
}
