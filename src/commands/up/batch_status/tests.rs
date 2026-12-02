use super::*;
use axum::{body::Body, http::Request};
use serde_json::Value;
use tower::ServiceExt;

fn temp() -> PathBuf {
    let dir = crate::config::test_root().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}
fn entry(phase: &str, evidence: Option<&str>) -> Value {
    json!({"experimentId":"e-1","runId": if evidence.is_some() {Some("r-1")} else {None},"phase":phase,"terminal":evidence.map(|e| json!({"evidenceStatus":e})),"generatePrompt":{"text":"never expose this"}})
}
fn snapshot() -> Value {
    json!({"schemaVersion":1,"campaignId":"test-2026","updatedAt":"2026-12-01T10:42:50.520743+00:00","targetPerTask":4,"tasks":{
        "unrelated":{"projectId":"q","blocked":"private","rounds":{}},
        "different-task-name":{"projectId":"p","blocked":"paused by supervisor","rounds":{
            "2":entry("settled",Some("invalid")),"3":entry("implement_pending",None),"1":entry("settled",Some("verified"))}}
    }})
}
fn write(dir: &FsPath, s: &Value) {
    fs::write(dir.join("state.json"), serde_json::to_vec(s).unwrap()).unwrap();
}

#[test]
fn binding_is_private_persistent_and_cancel_or_failed_rebind_preserves_it() {
    let data = temp();
    let dir = temp();
    let state = snapshot();
    write(&dir, &state);
    fs::write(dir.join("progress.json"), b"not a snapshot").unwrap();
    assert!(load_or_bind(&data, "p", None).unwrap().is_none());
    let batch = serde_json::to_value(load_or_bind(&data, "p", Some(&dir)).unwrap()).unwrap();
    assert_eq!(
        batch,
        json!({"campaignId":"test-2026","updatedAt":state["updatedAt"],"target":4,"completed":2,"verified":1,"invalid":1,"blocked":"paused by supervisor","last":{"number":2,"experimentId":"e-1","runId":"r-1","phase":"settled","evidenceStatus":"invalid"},"current":{"number":3,"experimentId":"e-1","runId":null,"phase":"implement_pending","evidenceStatus":null},"next":4})
    );
    assert!(load_or_bind(&data, "q", None).unwrap().is_none());
    let binding = data.join("batch-status-p.json");
    let bytes = fs::read(&binding).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            binding.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let other = temp();
    assert!(load_or_bind(&data, "p", Some(&other)).is_err());
    assert_eq!(
        serde_json::to_value(load_or_bind(&data, "p", None).unwrap()).unwrap(),
        batch
    );
    assert_eq!(fs::read(&binding).unwrap(), bytes);
    assert_eq!(
        fs::read(dir.join("state.json")).unwrap(),
        serde_json::to_vec(&state).unwrap()
    );
    fs::write(data.join("batch-status-q.json"), &bytes).unwrap();
    assert!(load_or_bind(&data, "q", None).is_err());
    fs::remove_file(dir.join("state.json")).unwrap();
    assert!(load_or_bind(&data, "p", None).is_err());
}

#[test]
fn sequential_snapshots_distinguish_empty_paused_and_finished() {
    let dir = temp();
    let mut s = snapshot();
    let rounds = &mut s["tasks"]["different-task-name"]["rounds"];
    *rounds = json!({});
    write(&dir, &s);
    let b = read_snapshot(&dir, "p").unwrap();
    assert!(b.last.is_none() && b.current.is_none());
    assert_eq!(b.next, Some(1));
    s["targetPerTask"] = json!(11);
    for n in 1..=11 {
        s["tasks"]["different-task-name"]["rounds"][n.to_string()] =
            entry("settled", Some("verified"));
    }
    write(&dir, &s);
    let b = read_snapshot(&dir, "p").unwrap();
    assert_eq!(
        (b.completed, b.last.unwrap().number, b.next),
        (11, 11, None)
    );
    s["targetPerTask"] = json!(30);
    write(&dir, &s);
    let b = read_snapshot(&dir, "p").unwrap();
    assert!(b.current.is_none() && b.blocked.is_some());
    assert_eq!(b.next, Some(12));
}

#[test]
fn malformed_and_ambiguous_snapshots_fail_closed() {
    let dir = temp();
    for (pointer, value) in [
        ("/schemaVersion", json!(2)),
        ("/targetPerTask", json!(2)),
        ("/updatedAt", json!("2026-13-32T99:60:00Z")),
        ("/tasks/unrelated/projectId", json!("p")),
        ("/tasks/different-task-name/projectId", json!("other")),
        (
            "/tasks/different-task-name/rounds/2/terminal/evidenceStatus",
            json!("pending"),
        ),
        ("/tasks/different-task-name/rounds/1/phase", json!("new")),
        (
            "/tasks/different-task-name/rounds/1/experimentId",
            json!("../other"),
        ),
    ] {
        let mut s = snapshot();
        *s.pointer_mut(pointer).unwrap() = value;
        write(&dir, &s);
        assert!(read_snapshot(&dir, "p").is_err(), "{pointer}");
    }
    let mut s = snapshot();
    s["tasks"]["different-task-name"]["rounds"]["3"]
        .as_object_mut()
        .unwrap()
        .remove("terminal");
    write(&dir, &s);
    assert!(read_snapshot(&dir, "p").is_err());
    let mut foreign_error = snapshot();
    foreign_error["tasks"]["unrelated"]["rounds"] = json!("other project's private text");
    write(&dir, &foreign_error);
    let error = read_snapshot(&dir, "p").err().unwrap();
    assert!(!format!("{error:#}").contains("private text"));
    let mut duplicate = snapshot();
    duplicate["tasks"]["different-task-name"]["rounds"] = json!("DUPLICATE_ROUNDS");
    let row = entry("new", None);
    let text = duplicate.to_string().replace(
        "\"DUPLICATE_ROUNDS\"",
        &format!(r#"{{"1":{row},"1":{row}}}"#),
    );
    fs::write(dir.join("state.json"), text).unwrap();
    assert!(read_snapshot(&dir, "p").is_err());
    File::create(dir.join("state.json"))
        .unwrap()
        .set_len(STATE_LIMIT + 1)
        .unwrap();
    assert!(read_snapshot(&dir, "p")
        .err()
        .unwrap()
        .to_string()
        .contains("limit"));
}

#[cfg(unix)]
#[test]
fn no_links_directories_or_fifo_are_followed_even_after_binding() {
    use std::os::unix::fs::symlink;
    let data = temp();
    let root = temp();
    let dir = root.join("ledger");
    fs::create_dir(&dir).unwrap();
    write(&dir, &snapshot());
    load_or_bind(&data, "p", Some(&dir)).unwrap();
    let file = dir.join("state.json");
    fs::rename(&file, dir.join("elsewhere")).unwrap();
    symlink(dir.join("elsewhere"), &file).unwrap();
    assert!(load_or_bind(&data, "p", None).is_err());
    fs::remove_file(&file).unwrap();
    fs::rename(dir.join("elsewhere"), &file).unwrap();
    let outside = temp();
    write(&outside, &snapshot());
    fs::rename(&dir, root.join("moved")).unwrap();
    symlink(&outside, &dir).unwrap();
    assert!(load_or_bind(&data, "p", None).is_err());
    assert!(load_or_bind(&data, "p", Some(&dir.join(".."))).is_err());
    let path = outside.join("state.json");
    fs::remove_file(&path).unwrap();
    let path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: the NUL-terminated path points into the test's temporary folder.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    assert!(read_snapshot(&outside, "p").is_err());
    let binding = data.join("batch-status-p.json");
    fs::remove_file(&binding).unwrap();
    symlink(data.join("missing"), &binding).unwrap();
    assert!(load_or_bind(&data, "p", None).is_err());
}

#[tokio::test]
async fn http_contract_empty_bound_and_invalid_requests_without_opening_picker() {
    if !crate::config::in_test_child(&[]) {
        return;
    }
    use crate::commands::{
        up::{router, tests::test_state},
        up_remote::Reach,
    };
    let store = Store::open().unwrap();
    store.begin_immediate().and_then(|tx| { tx.execute("INSERT INTO local_projects(id,name,slug,github_owner,github_repo,repo_path,created_at,updated_at) VALUES('p','Batch fixture','batch-fixture','','','/unused',0,0)",[])?; tx.commit()?; Ok(()) }).unwrap();
    let app = router(test_state(), None, Reach::Loopback);
    let url = "/api/projects/p/batch-status";
    async fn call(app: &Router, method: &str, url: &str, body: &str) -> (StatusCode, Value) {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(url)
                    .header("host", "localhost")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap();
        (
            r.status(),
            serde_json::from_slice(&axum::body::to_bytes(r.into_body(), 10000).await.unwrap())
                .unwrap(),
        )
    }
    assert_eq!(
        call(&app, "GET", url, "").await,
        (StatusCode::OK, json!({"batch":null}))
    );
    for (method, uri, body, status) in [
        ("POST", url, "{}", 400),
        ("GET", "/api/projects/p/batch-status?path=/tmp", "", 400),
        ("POST", "/api/projects/p/batch-status?dir=.", "", 400),
        ("POST", "/api/projects/unknown/batch-status", "", 404),
        ("GET", "/api/projects/%2E%2E%2Fother/batch-status", "", 400),
    ] {
        assert_eq!(call(&app, method, uri, body).await.0.as_u16(), status);
    }
    let dir = temp().join(if cfg!(unix) {
        "selected batch folder "
    } else {
        "selected batch folder"
    });
    fs::create_dir(&dir).unwrap();
    write(&dir, &snapshot());
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        // Only the OS dialog is fake; POST still goes through the real picker adapter and persistence.
        let bin = temp();
        let shim = bin.join("osascript");
        fs::write(&shim, "#!/bin/sh\nif test -z \"$FIXTURE_PICKED\"; then printf 'User canceled. (-128)\\n' >&2; exit 1; fi\nprintf '%s\\n' \"$FIXTURE_PICKED\"\n").unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
        std::env::set_var("PATH", bin);
        std::env::remove_var("FIXTURE_PICKED");
        assert_eq!(
            call(&app, "POST", url, "").await,
            (StatusCode::OK, json!({"batch":null}))
        );
        std::env::set_var("FIXTURE_PICKED", &dir);
        let bound = call(&app, "POST", url, "").await;
        assert_eq!(bound.0, StatusCode::OK);
        std::env::remove_var("FIXTURE_PICKED");
        assert_eq!(call(&app, "POST", url, "").await, bound);
    }
    #[cfg(not(target_os = "macos"))]
    load_or_bind(&store.data_dir().canonicalize().unwrap(), "p", Some(&dir)).unwrap();
    let (code, b) = call(&app, "GET", url, "").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(b["batch"]["completed"], 2);
    let mut remote = test_state();
    remote.remote_instance_id = Some("fixture".into());
    let remote = router(remote, None, Reach::Loopback);
    for method in ["GET", "POST"] {
        assert_eq!(
            call(&remote, method, url, "").await.0,
            StatusCode::FORBIDDEN
        );
    }
}
