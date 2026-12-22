//! A fake ACP agent (Python) that writes straight to disk with its own file
//! calls. psi must list those files as "Written outside review", keep the edit
//! card until the agent has earned "writes through psi", and refuse undecided
//! writes outside git until then. Skipped when python3 is not installed.

use psi_core::{AcpClient, AcpEvent, AgentCommand, Decision, MultiRoot, PermissionHub, Policy};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::mpsc;

const FAKE: &str = r#"
import sys, json
def send(o): sys.stdout.write(json.dumps(o) + "\n"); sys.stdout.flush()
def ask(i, method, params):
    send({"jsonrpc": "2.0", "id": i, "method": method, "params": params})
    while True:
        m = json.loads(sys.stdin.readline())
        if m.get("id") == i and "method" not in m: return m
def edit_card(i):
    p = ask(i, "session/request_permission", {"sessionId": "s1", "toolCall": {"kind": "edit"}, "options": [{"optionId": "ok", "name": "Allow", "kind": "allow_once"}, {"optionId": "no", "name": "Deny", "kind": "reject_once"}]})
    return p["result"]["outcome"].get("optionId") == "ok"
n = 100
while True:
    line = sys.stdin.readline()
    if not line: break
    m = json.loads(line)
    if m.get("method") == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"protocolVersion": 1, "agentCapabilities": {}}})
    elif m.get("method") == "session/new":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"sessionId": "s1"}})
    elif m.get("method") == "session/prompt":
        mode, cwd = m["params"]["prompt"][0]["text"].split("|")
        n += 10
        stop = "end_turn"
        if mode == "silent":
            w = ask(n, "fs/write_text_file", {"sessionId": "s1", "path": cwd + "/silent.txt", "content": "s"})
            stop = "refused" if "error" in w else "end_turn"
        elif edit_card(n):
            ask(n + 1, "fs/write_text_file", {"sessionId": "s1", "path": cwd + "/staged.txt", "content": mode})
            if mode == "direct":
                open(cwd + "/direct.txt", "w").write("written with my own tools")
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"stopReason": stop}})
"#;

#[tokio::test]
async fn writes_outside_review_are_caught_and_cost_trust() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        eprintln!("python3 missing, skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    std::fs::create_dir(&work).unwrap();
    std::fs::write(work.join("a.txt"), "hello").unwrap();
    let script = dir.path().join("fake.py");
    std::fs::write(&script, FAKE).unwrap();
    let mut m = MultiRoot::default();
    m.add(&work, "").unwrap();
    let root = m.primary().unwrap().info.path.clone();
    let roots = Arc::new(RwLock::new(m));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let hub = PermissionHub::default();
    let args = vec![script.to_string_lossy().into_owned()];
    let agent = AcpClient::spawn(AgentCommand { program: "python3", args: &args, env: &[] }, roots.clone(), tx, hub.clone(), Arc::new(Policy::default())).await.unwrap();
    agent.initialize().await.unwrap();
    let sid = agent.new_session(&root, &[]).await.unwrap();

    // "The UI": approve every card, count them, keep every event.
    let cards = Arc::new(AtomicUsize::new(0));
    let seen: Arc<Mutex<Vec<AcpEvent>>> = Arc::default();
    let (c, s, h) = (cards.clone(), seen.clone(), hub.clone());
    tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if let AcpEvent::Permission { request_id, .. } = &ev {
                c.fetch_add(1, Ordering::SeqCst);
                h.decide(request_id, Decision::Approve).await;
            }
            s.lock().unwrap().push(ev);
        }
    });
    let slash = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
    let cwd = slash(&root);
    let turn = |mode: &str| format!("{mode}|{cwd}");
    let outside = async |seen: &Arc<Mutex<Vec<AcpEvent>>>| -> Vec<String> {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await; // let "the UI" catch up
        seen.lock().unwrap().iter().filter_map(|e| match e { AcpEvent::WrittenOutside { files } => Some(files.iter().map(|f| f.rel.clone()).collect::<Vec<_>>()), _ => None }).flatten().collect()
    };

    // 1. Not trusted, no decision, not a git folder: refused.
    assert_eq!(agent.prompt(&sid, &turn("silent")).await.unwrap(), "refused");

    // 2. Writes one file through psi and one with its own tools.
    assert_eq!(agent.prompt(&sid, &turn("direct")).await.unwrap(), "end_turn");
    assert_eq!(cards.load(Ordering::SeqCst), 1, "untrusted: the edit shows its card");
    assert_eq!(outside(&seen).await, vec!["direct.txt"], "the staged file is not written outside review");
    assert!(!agent.writes_through_psi());
    let listed = agent.outside.list().unwrap();
    assert!(listed[0].revertable && listed[0].status == "A");
    agent.outside.revert(&roots.read().unwrap(), &listed[0].path).unwrap();
    assert!(!work.join("direct.txt").exists(), "Revert deletes a file the agent created");

    // 3. A clean turn through psi: still a card this time, then trust is earned.
    assert_eq!(agent.prompt(&sid, &turn("acp")).await.unwrap(), "end_turn");
    assert_eq!(cards.load(Ordering::SeqCst), 2);
    assert!(agent.writes_through_psi());

    // 4. Trusted: edits go to staging without a card.
    assert_eq!(agent.prompt(&sid, &turn("acp")).await.unwrap(), "end_turn");
    assert_eq!(cards.load(Ordering::SeqCst), 2, "trusted: no card, staging is the gate");

    // 5. Writes outside again: caught, and trust is lost.
    assert_eq!(agent.prompt(&sid, &turn("direct")).await.unwrap(), "end_turn");
    assert_eq!(outside(&seen).await, vec!["direct.txt", "direct.txt"]);
    assert!(!agent.writes_through_psi());
    assert_eq!(agent.prompt(&sid, &turn("acp")).await.unwrap(), "end_turn");
    assert_eq!(cards.load(Ordering::SeqCst), 3, "the card is back");

    // Only staging ever touched staged.txt: it is not on disk.
    assert!(!work.join("staged.txt").exists());
    agent.kill().await;
}
