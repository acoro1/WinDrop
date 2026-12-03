//! Actual HTTP/TLS sockets. No in-memory router substitutes for these tests.
use super::*;
use reqwest::{Client, Response, StatusCode};
use serde_json::{json, Value};
use sha2::Digest;

#[test]
fn empty_download_verification_waits_for_worker_publication() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let f = Fixture::new().await;
        let (_, cookie) = f.approved().await;
        let path = f.dir.path().join("empty.bin");
        std::fs::write(&path, []).unwrap();
        f.s.share(vec![path.to_string_lossy().into_owned()])
            .unwrap();
        let file = f.s.snapshot().unwrap().files[0].id.clone();
        let transfer: Transfer = f
            .client
            .post(format!("{}/api/downloads", f.url))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .json(&json!({"fileId":file}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        // Deliberately occupy the sole blocking worker. An empty HTTP response can
        // finish without that worker ever running, reproducing the hosted-CI race.
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let held = tokio::task::spawn_blocking(move || {
            ready_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        });
        ready_rx.await.unwrap();
        let response = f
            .client
            .get(format!("{}/download/{}", f.url, transfer.id))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap();
        assert!(response.bytes().await.unwrap().is_empty());
        assert_eq!(f.s.lock().transfers[&transfer.id].info.phase, "accepted");
        let request = f
            .client
            .post(format!("{}/api/downloads/{}/verify", f.url, transfer.id))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .json(&json!({"sha256":files::digest(&[])}));
        let verification = tokio::spawn(async move { request.send().await.unwrap() });
        tokio::time::sleep(Duration::from_millis(75)).await;
        let rejected_before_publication = verification.is_finished();
        release_tx.send(()).unwrap();
        held.await.unwrap();
        let result = verification.await.unwrap();
        assert!(
            !rejected_before_publication,
            "Valid receipt must wait for stream worker publication"
        );
        assert_eq!(result.status(), StatusCode::OK);
        assert_eq!(f.s.lock().transfers[&transfer.id].info.phase, "completed");
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stalled_reader_cancel_releases_stream_permit() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let path = f.dir.path().join("stalled.bin");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(32 * 1024 * 1024)
        .unwrap();
    f.s.share(vec![path.to_string_lossy().into_owned()])
        .unwrap();
    let file = f.s.snapshot().unwrap().files[0].id.clone();
    let t: Transfer = f
        .client
        .post(format!("{}/api/downloads", f.url))
        .header("cookie", &cookie)
        .header("x-windrop", "1")
        .json(&json!({"fileId":file}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let _held = f
        .client
        .get(format!("{}/download/{}", f.url, t.id))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    f.s.cancel(&t.id).unwrap();
    let streams = f.s.0.streams.lock().unwrap().clone();
    let permits = tokio::time::timeout(Duration::from_secs(2), streams.acquire_many_owned(2))
        .await
        .unwrap()
        .unwrap();
    drop(permits);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zip_collision_names_preserve_originals_and_reserved_manifest() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let mut paths = vec![];
    for (folder, name, data) in [
        ("one", "same.wav", b"aaa".as_slice()),
        ("two", "same.wav", b"bbb".as_slice()),
        ("three", "SHA256SUMS.txt", b"user file".as_slice()),
    ] {
        let dir = f.dir.path().join(folder);
        std::fs::create_dir(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, data).unwrap();
        paths.push(p.to_string_lossy().into_owned());
    }
    f.s.share(paths).unwrap();
    let ids: Vec<_> =
        f.s.snapshot()
            .unwrap()
            .files
            .into_iter()
            .map(|f| f.id)
            .collect();
    let t: Transfer = f
        .client
        .post(format!("{}/api/bundles", f.url))
        .header("cookie", &cookie)
        .header("x-windrop", "1")
        .json(&json!({"fileIds":ids}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let data = f
        .client
        .get(format!("{}/bundle/{}", f.url, t.id))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
    assert_eq!(zip.len(), 4);
    for name in [
        "same.wav",
        "same (1).wav",
        "SHA256SUMS (1).txt",
        "SHA256SUMS.txt",
    ] {
        assert!(zip.by_name(name).is_ok(), "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn batches_zip_originals_duplicates_and_verified_archive() {
    for count in [2, 5, 10, 20] {
        let f = Fixture::new().await;
        let (_, cookie) = f.approved().await;
        let mut paths = vec![];
        for i in 0..count {
            let path = f.dir.path().join(format!("original-{i}.wav"));
            std::fs::write(&path, vec![i as u8; i * 97]).unwrap();
            paths.push(path.to_string_lossy().to_string());
            let id = f
                .offer(&cookie, &format!("incoming-{i}.flp"), (i * 97) as u64)
                .await;
            f.s.receive(&id, true).unwrap();
            if i > 0 {
                assert_eq!(
                    f.block(&cookie, &id, 0, vec![i as u8; i * 97], None)
                        .await
                        .status(),
                    StatusCode::OK
                );
            }
            assert_eq!(
                f.complete(&cookie, &id, &files::digest(&vec![i as u8; i * 97]))
                    .await
                    .status(),
                StatusCode::OK
            );
        }
        f.s.share(paths).unwrap();
        let ids: Vec<_> =
            f.s.snapshot()
                .unwrap()
                .files
                .iter()
                .map(|v| v.id.clone())
                .collect();
        let r = f
            .client
            .post(format!("{}/api/bundles", f.url))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .json(&json!({"fileIds":ids}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let t: Transfer = r.json().await.unwrap();
        let data = f
            .client
            .get(format!("{}/bundle/{}", f.url, t.id))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        assert_eq!(zip.len(), count + 1);
        for i in 0..count {
            use std::io::Read;
            let mut bytes = vec![];
            zip.by_name(&format!("original-{i}.wav"))
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            assert_eq!(bytes, vec![i as u8; i * 97]);
        }
        assert!(zip.by_name("SHA256SUMS.txt").is_ok());
        // Await stream worker state publication before confirming the saved ZIP.
        for _ in 0..100 {
            if f.s.lock().transfers[&t.id].info.sha256.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let r = f
            .client
            .post(format!("{}/api/downloads/{}/verify", f.url, t.id))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .json(&json!({"sha256":files::digest(&data)}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn final_verification_respects_stream_limit_and_update_excludes_offers() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let id = f.offer(&cookie, "empty.wav", 0).await;
    f.s.receive(&id, true).unwrap();
    let semaphore = f.s.0.streams.lock().unwrap().clone();
    let permits = semaphore.clone().acquire_many_owned(2).await.unwrap();
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(b"")).await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(f.s.lock().transfers[&id].info.phase, "ready");
    assert!(f.s.begin_update().is_err());
    drop(permits);
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(b"")).await.status(),
        StatusCode::OK
    );
    f.s.begin_update().unwrap();
    assert_eq!(
        f.client
            .post(format!("{}/api/uploads", f.url))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .json(&json!({"name":"late.bin","size":0}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    f.s.end_update();
}

struct Fixture {
    s: DirectTransport,
    dir: tempfile::TempDir,
    url: String,
    client: Client,
}
impl Fixture {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let s = DirectTransport::new(dir.path().join("data"), dir.path().join("received"));
        s.start("127.0.0.1".into(), 0, true).await.unwrap();
        let url = s.lock().origin.clone();
        Self {
            s,
            dir,
            url,
            client: Client::builder().no_proxy().build().unwrap(),
        }
    }
    async fn pair(&self) -> (String, String) {
        self.s.rotate().unwrap();
        let token = self.s.lock().pair_token.clone();
        let r = self
            .client
            .post(format!("{}/api/pair", self.url))
            .header("x-windrop", "1")
            .json(&json!({"token":token,"name":"Browser test"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let cookie = r.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();
        let d: Device = r.json().await.unwrap();
        (d.id, cookie)
    }
    async fn approved(&self) -> (String, String) {
        let (id, c) = self.pair().await;
        self.s.pair(&id, true).unwrap();
        (id, c)
    }
    async fn offer(&self, cookie: &str, name: &str, size: u64) -> String {
        let r = self
            .client
            .post(format!("{}/api/uploads", self.url))
            .header("x-windrop", "1")
            .header("cookie", cookie)
            .json(&json!({"name":name,"size":size}))
            .send()
            .await
            .unwrap();
        assert_eq!(
            r.status(),
            StatusCode::OK,
            "{}",
            r.text().await.unwrap_or_default()
        );
        r.json::<Transfer>().await.unwrap().id
    }
    async fn block(
        &self,
        cookie: &str,
        id: &str,
        offset: u64,
        data: Vec<u8>,
        hash: Option<String>,
    ) -> Response {
        let hash = hash.unwrap_or_else(|| files::digest(&data));
        self.client
            .put(format!(
                "{}/api/uploads/{id}/block?offset={offset}",
                self.url
            ))
            .header("x-windrop", "1")
            .header("cookie", cookie)
            .header("x-block-sha256", hash)
            .body(data)
            .send()
            .await
            .unwrap()
    }
    async fn complete(&self, cookie: &str, id: &str, hash: &str) -> Response {
        self.client
            .post(format!("{}/api/uploads/{id}/complete", self.url))
            .header("x-windrop", "1")
            .header("cookie", cookie)
            .json(&json!({"sha256":hash}))
            .send()
            .await
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.s.stop();
    }
}

#[tokio::test]
async fn terminal_receipt_remains_available_after_session_cache_pruning() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let id = f.offer(&cookie, "pruned-empty.wav", 0).await;
    f.s.receive(&id, true).unwrap();
    let digest = files::digest(b"");
    let result = f.complete(&cookie, &id, &digest).await;
    assert_eq!(result.status(), StatusCode::OK);

    // Fill the live cache with old terminal metadata. The receipt under test
    // was written and archived by the real upload route.
    {
        let mut c = f.s.lock();
        let completed = c.transfers[&id].info.clone();
        for n in 0..128 {
            let fake_id = format!("old-{n}");
            c.transfers.insert(
                fake_id.clone(),
                Entry {
                    info: Transfer {
                        id: fake_id,
                        ..completed.clone()
                    },
                    cancel: CancellationToken::new(),
                    file_id: None,
                    bundle: vec![],
                },
            );
        }
    }
    f.s.expire();
    assert!(!f.s.lock().transfers.contains_key(&id));

    let status = |path: String, cookie: String| {
        f.client
            .get(format!("{}{path}", f.url))
            .header("cookie", cookie)
            .header("x-windrop", "1")
            .send()
    };
    let state: serde_json::Value = status("/api/state".into(), cookie.clone())
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let transfers = state["transfers"].as_array().unwrap();
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0]["id"], id);
    let path = format!("/api/uploads/{id}");
    let receipt: serde_json::Value = status(path.clone(), cookie.clone())
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(receipt["transfer"]["phase"], "completed");
    let retried: Transfer = f
        .complete(&cookie, &id, &digest)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(retried.sha256.as_deref(), Some(digest.as_str()));

    let (_, other_cookie) = f.approved().await;
    assert_eq!(
        status(path, other_cookie).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn destination_configuration_failure_does_not_change_memory_or_persisted_settings() {
    let f = Fixture::new().await;
    let first = f.dir.path().join("first");
    f.s.set_destination(first.clone()).unwrap();
    let settings_file = f.dir.path().join("data/direct-settings.json");
    let backup = f.dir.path().join("data/settings-backup.json");
    let saved = std::fs::read(&settings_file).unwrap();
    std::fs::rename(&settings_file, &backup).unwrap();
    std::fs::create_dir(&settings_file).unwrap();
    std::fs::write(settings_file.join("blocker"), b"keep").unwrap();
    assert!(f.s.set_destination(f.dir.path().join("second")).is_err());
    assert_eq!(
        f.s.snapshot().unwrap().settings.destination,
        first.canonicalize().unwrap()
    );
    assert_eq!(std::fs::read(&backup).unwrap(), saved);
    std::fs::remove_file(settings_file.join("blocker")).unwrap();
    std::fs::remove_dir(&settings_file).unwrap();
    std::fs::rename(backup, settings_file).unwrap();
    let restored = DirectTransport::new(f.dir.path().join("data"), f.dir.path().join("fallback"));
    assert_eq!(
        restored.snapshot().unwrap().settings.destination,
        first.canonicalize().unwrap()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn destination_change_pins_active_uploads_preserves_sessions_and_persists_history() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let bytes = b"original audio bytes";
    let id = f.offer(&cookie, "original.wav", bytes.len() as u64).await;
    f.s.receive(&id, true).unwrap();
    assert_eq!(
        f.block(&cookie, &id, 0, bytes[..5].to_vec(), None)
            .await
            .status(),
        StatusCode::OK
    );
    let next = f.dir.path().join("next-folder");
    f.s.set_destination(next.clone()).unwrap();
    assert!(f.s.snapshot().unwrap().running);
    assert_eq!(
        f.s.snapshot().unwrap().origin.as_deref(),
        Some(f.url.as_str())
    );
    assert!(f
        .s
        .set_destination(PathBuf::from("relative-folder"))
        .is_err());
    assert_eq!(
        f.block(&cookie, &id, 5, bytes[5..].to_vec(), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(bytes))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        std::fs::read(f.dir.path().join("received/original.wav")).unwrap(),
        bytes
    );
    assert!(!next.join("original.wav").exists());
    assert_eq!(
        f.s.folder(Some(&id)).unwrap(),
        f.dir.path().join("received")
    );
    let second = f.offer(&cookie, "original.wav", bytes.len() as u64).await;
    f.s.receive(&second, true).unwrap();
    assert_eq!(
        f.block(&cookie, &second, 0, bytes.to_vec(), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.complete(&cookie, &second, &files::digest(bytes))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(std::fs::read(next.join("original.wav")).unwrap(), bytes);
    let collision = f.offer(&cookie, "original.wav", 1).await;
    assert!(f.s.receive(&collision, true).is_err());
    let collision_result = f.s.lock().transfers[&collision].info.clone();
    assert_eq!(collision_result.phase, "failed");
    assert!(collision_result
        .error
        .unwrap()
        .contains("no se sobrescribirá"));
    assert!(f.s.folder(Some(&collision)).is_err());
    let restored = DirectTransport::new(f.dir.path().join("data"), f.dir.path().join("fallback"));
    assert_eq!(
        restored.snapshot().unwrap().settings.destination,
        next.canonicalize().unwrap()
    );
    assert_eq!(
        restored.folder(Some(&id)).unwrap(),
        f.dir.path().join("received")
    );
    assert_eq!(
        restored.snapshot().unwrap().receipts[&id].peer_name,
        "Browser test"
    );
    let remote: Value = f
        .client
        .get(format!("{}/api/state", f.url))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(remote.get("receipts").is_none());
    assert!(!remote.to_string().contains("next-folder"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_uses_bound_ip_despite_saved_tls_hostname_and_reports_requests() {
    let dir = tempfile::tempdir().unwrap();
    let s = DirectTransport::new(dir.path().join("data"), dir.path().join("received"));
    let mut settings = s.snapshot().unwrap().settings;
    settings.hostname = "unresolvable.invalid".into();
    s.configure(settings).unwrap();
    let state = s.start("127.0.0.1".into(), 0, true).await.unwrap();
    let origin = state.origin.unwrap();
    assert_eq!(origin, format!("http://{}", state.listen_address.unwrap()));
    assert!(state.url.unwrap().starts_with(&format!("{origin}/#")));
    let client = Client::builder().no_proxy().build().unwrap();
    for path in ["/", "/client.js"] {
        let r = client.get(format!("{origin}{path}")).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()["cache-control"], "no-store");
        assert!(!r.bytes().await.unwrap().is_empty());
    }
    let r = client
        .get(&origin)
        .header("Host", "evil.invalid")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let status = s.snapshot().unwrap();
    assert_eq!(status.requests_received, 3);
    assert_eq!(status.remote_requests_received, 0);
    assert!(status.logs.iter().any(|l| l.event == "request_denied"));
    assert!(s.probe().await.unwrap().contains("Safari pendiente"));
    s.stop();
    assert!(s.snapshot().unwrap().listen_address.is_none());
    assert!(s.probe().await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn verification_status_remains_responsive_and_can_be_cancelled() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let bytes = vec![0x73; files::BLOCK_SIZE];
    let id = f
        .offer(&cookie, "cancel-verification.bin", bytes.len() as u64)
        .await;
    f.s.receive(&id, true).unwrap();
    assert_eq!(
        f.block(&cookie, &id, 0, bytes.clone(), None).await.status(),
        StatusCode::OK
    );
    // Gate access to the real temporary file so cancellation is deterministic,
    // independent of disk speed. All API operations still cross actual TCP.
    let upload = f.s.lock().uploads[&id].clone();
    let (held_tx, held_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let gate = tokio::task::spawn_blocking(move || {
        let _file = upload.lock().unwrap();
        let _ = held_tx.send(());
        let _ = release_rx.recv_timeout(Duration::from_secs(30));
    });
    held_rx.await.unwrap();
    let client = f.client.clone();
    let url = format!("{}/api/uploads/{id}/complete", f.url);
    let session = cookie.clone();
    let completion = tokio::spawn(async move {
        client
            .post(url)
            .header("x-windrop", "1")
            .header("cookie", session)
            .json(&json!({"sha256":files::digest(&bytes)}))
            .send()
            .await
            .unwrap()
    });
    tokio::time::timeout(Duration::from_secs(5), async {
        while f.s.lock().transfers[&id].info.phase != "verifying" {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .unwrap();
    let status: Value = f
        .client
        .get(format!("{}/api/uploads/{id}", f.url))
        .header("cookie", &cookie)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status["transfer"]["phase"], "verifying");
    assert!(status["prefixSha256"].is_null());
    assert_eq!(
        f.client
            .delete(format!("{}/api/uploads/{id}", f.url))
            .header("cookie", &cookie)
            .header("x-windrop", "1")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NO_CONTENT
    );
    release_tx.send(()).unwrap();
    gate.await.unwrap();
    assert_eq!(completion.await.unwrap().status(), StatusCode::GONE);
    assert!(!f
        .dir
        .path()
        .join("received/cancel-verification.bin")
        .exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pairing_confirmation_auth_expiration_revocation_and_origin_isolation() {
    let f = Fixture::new().await;
    assert!(f.s.snapshot().unwrap().qr_svg.unwrap().contains("<svg"));
    assert_eq!(
        f.client
            .get(format!("{}/api/state", f.url))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let token = f.s.lock().pair_token.clone();
    let first = f
        .client
        .post(format!("{}/api/pair", f.url))
        .header("x-windrop", "1")
        .json(&json!({"token":token,"name":"First browser"}))
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let cookie = first.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let peer = first.json::<Device>().await.unwrap().id;
    let replay = f
        .client
        .post(format!("{}/api/pair", f.url))
        .header("x-windrop", "1")
        .json(&json!({"token":token,"name":"replay"}))
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::UNAUTHORIZED);
    let state: Value = f
        .client
        .get(format!("{}/api/state", f.url))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(state["device"]["phase"], "pending");
    assert_eq!(state["files"], json!([]));
    assert_eq!(
        f.client
            .post(format!("{}/api/uploads", f.url))
            .header("x-windrop", "1")
            .header("cookie", &cookie)
            .json(&json!({"name":"x","size":1}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    f.s.pair(&peer, true).unwrap();
    for (header, value) in [
        ("origin", "http://evil.invalid"),
        ("host", "attacker.invalid"),
        ("sec-fetch-site", "cross-site"),
    ] {
        assert_eq!(
            f.client
                .get(format!("{}/api/state", f.url))
                .header("cookie", &cookie)
                .header(header, value)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    f.s.lock().devices.get_mut(&peer).unwrap().expires_at = now() - 1;
    assert_eq!(
        f.client
            .get(format!("{}/api/state", f.url))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    f.s.expire();
    assert!(f.s.lock().devices.is_empty());
    let (peer, cookie) = f.approved().await;
    let revoked_offer = f.offer(&cookie, "revoked.wav", 1).await;
    f.s.revoke(&peer).unwrap();
    assert_eq!(
        f.s.snapshot().unwrap().receipts[&revoked_offer].peer_name,
        "Browser test"
    );
    assert_eq!(
        f.client
            .get(format!("{}/api/state", f.url))
            .header("cookie", cookie)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    f.s.rotate().unwrap();
    let token = f.s.lock().pair_token.clone();
    f.s.lock().pairing_expires_at = now() - 1;
    assert_eq!(
        f.client
            .post(format!("{}/api/pair", f.url))
            .header("x-windrop", "1")
            .json(&json!({"token":token,"name":"expired"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert!(!serde_json::to_string(&f.s.snapshot().unwrap())
        .unwrap()
        .contains("secretHash"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn original_audio_and_arbitrary_files_round_trip_with_sha256() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    for name in [
        "24bit-96khz.wav",
        "music.mp3",
        "lossless.flac",
        "song.aiff",
        "song.aac",
        "song.m4a",
        "song.alac",
        "song.ogg",
        "song.opus",
        "song.midi",
        "project.flp",
        "project.als",
        "sample.unknown",
        "noextension",
        "empty",
    ] {
        let mut data=b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\0\x77\x01\0\0\x65\x04\0\x03\0\x18\0data\0\0\0\0".to_vec();
        if name == "empty" {
            data.clear();
        } else {
            data.extend((0..8192).map(|i| (i % 251) as u8));
        }
        let source = f.dir.path().join(name);
        std::fs::write(&source, &data).unwrap();
        f.s.share(vec![source.to_string_lossy().into_owned()])
            .unwrap();
        let shared = f.s.snapshot().unwrap().files[0].clone();
        assert_eq!(shared.sha256, files::digest(&data));
        let r = f
            .client
            .post(format!("{}/api/downloads", f.url))
            .header("x-windrop", "1")
            .header("cookie", &cookie)
            .json(&json!({"fileId":shared.id}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let t: Transfer = r.json().await.unwrap();
        let r = f
            .client
            .get(format!("{}/download/{}", f.url, t.id))
            .header("cookie", &cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(r.headers()["x-content-sha256"], files::digest(&data));
        assert_eq!(r.bytes().await.unwrap().as_ref(), data);
        let r = f
            .client
            .post(format!("{}/api/downloads/{}/verify", f.url, t.id))
            .header("x-windrop", "1")
            .header("cookie", &cookie)
            .json(&json!({"sha256":files::digest(&data)}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let incoming = f.offer(&cookie, name, data.len() as u64).await;
        f.s.receive(&incoming, true).unwrap();
        if !data.is_empty() {
            assert_eq!(
                f.block(&cookie, &incoming, 0, data.clone(), None)
                    .await
                    .status(),
                StatusCode::OK
            );
        }
        assert_eq!(
            f.complete(&cookie, &incoming, &files::digest(&data))
                .await
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            std::fs::read(f.dir.path().join("received").join(name)).unwrap(),
            data
        );
    }
    assert!(f
        .s
        .snapshot()
        .unwrap()
        .history
        .iter()
        .all(|t| t.phase == "completed" && t.sha256.is_some()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn verified_resume_corrupt_blocks_safe_retries_cancel_and_reject() {
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let id = f.offer(&cookie, "resume.wav", 6).await;
    assert_eq!(
        f.block(&cookie, &id, 0, b"abc".to_vec(), None)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    f.s.receive(&id, true).unwrap();
    assert_eq!(
        f.block(
            &cookie,
            &id,
            0,
            b"abc".to_vec(),
            Some(files::digest(b"wrong"))
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.block(&cookie, &id, 0, b"abc".to_vec(), None)
            .await
            .status(),
        StatusCode::OK
    );
    // A lost acknowledgment must not append an already committed block twice.
    assert_eq!(
        f.block(&cookie, &id, 0, b"abc".to_vec(), None)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let status: Value = f
        .client
        .get(format!("{}/api/uploads/{id}", f.url))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status["prefixSha256"], files::digest(b"abc"));
    assert_eq!(status["transfer"]["done"], 3);
    assert_eq!(
        f.block(&cookie, &id, 3, b"def".to_vec(), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(b"abcdef"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(b"abcdef"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        std::fs::read(f.dir.path().join("received/resume.wav")).unwrap(),
        b"abcdef"
    );
    let id = f.offer(&cookie, "bad.wav", 3).await;
    f.s.receive(&id, true).unwrap();
    f.block(&cookie, &id, 0, b"abc".to_vec(), None).await;
    assert_eq!(
        f.complete(&cookie, &id, &files::digest(b"different"))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let id = f.offer(&cookie, "cancel.mp3", 100).await;
    f.s.receive(&id, true).unwrap();
    f.block(&cookie, &id, 0, b"abc".to_vec(), None).await;
    f.s.cancel(&id).unwrap();
    assert!(!f.s.lock().uploads.contains_key(&id));
    let id = f.offer(&cookie, "rejected", 3).await;
    f.s.receive(&id, false).unwrap();
    assert_eq!(
        f.block(&cookie, &id, 0, b"abc".to_vec(), None)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::fs::read_dir(f.dir.path().join("received"))
            .unwrap()
            .count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_clobber_races_path_protection_and_session_ownership() {
    let f = Fixture::new().await;
    let (_, a) = f.approved().await;
    let (_, b) = f.approved().await;
    for name in ["../escaped", "C:\\escaped", "sub/file", "CON", "x:ads"] {
        assert_eq!(
            f.client
                .post(format!("{}/api/uploads", f.url))
                .header("x-windrop", "1")
                .header("cookie", &a)
                .json(&json!({"name":name,"size":3}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    let first = f.offer(&a, "same.wav", 3).await;
    let second = f.offer(&b, "same.wav", 3).await;
    f.s.receive(&first, true).unwrap();
    f.s.receive(&second, true).unwrap();
    assert_eq!(
        f.block(&b, &first, 0, b"bbb".to_vec(), None).await.status(),
        StatusCode::NOT_FOUND
    );
    f.block(&a, &first, 0, b"aaa".to_vec(), None).await;
    f.block(&b, &second, 0, b"bbb".to_vec(), None).await;
    assert_eq!(
        f.complete(&a, &first, &files::digest(b"aaa"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.complete(&b, &second, &files::digest(b"bbb"))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::fs::read(f.dir.path().join("received/same.wav")).unwrap(),
        b"aaa"
    );
    let other = Fixture::new().await;
    assert_eq!(
        other
            .client
            .get(format!("{}/api/state", other.url))
            .header("cookie", a)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let mut settings = f.s.snapshot().unwrap().settings;
    settings.quota_bytes = 2;
    assert!(f.s.configure(settings).is_err()); // no changing destinations mid-transfer
    assert!(f.s.start("0.0.0.0".into(), 0, true).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bounded_streaming_disconnect_and_range_downloads() {
    use tokio::io::AsyncWriteExt;
    let f = Fixture::new().await;
    let (_, cookie) = f.approved().await;
    let n = 32 * 1024 * 1024;
    let id = f.offer(&cookie, "stream.bin", n).await;
    f.s.receive(&id, true).unwrap();
    let chunk = vec![0x91; files::BLOCK_SIZE];
    let mut hash = Sha256::default();
    for offset in (0..n).step_by(files::BLOCK_SIZE) {
        hash.update(&chunk);
        assert_eq!(
            f.block(&cookie, &id, offset, chunk.clone(), None)
                .await
                .status(),
            StatusCode::OK
        );
    }
    let hash = files::hex(&hash.finalize());
    assert_eq!(
        f.complete(&cookie, &id, &hash).await.status(),
        StatusCode::OK
    );
    let path = f.dir.path().join("received/stream.bin");
    assert_eq!(files::hash_file(&File::open(&path).unwrap()).unwrap(), hash);
    f.s.share(vec![path.to_string_lossy().into_owned()])
        .unwrap();
    let source = f.s.snapshot().unwrap().files[0].clone();
    let t: Transfer = f
        .client
        .post(format!("{}/api/downloads", f.url))
        .header("x-windrop", "1")
        .header("cookie", &cookie)
        .json(&json!({"fileId":source.id}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let r = f
        .client
        .get(format!("{}/download/{}", f.url, t.id))
        .header("cookie", &cookie)
        .header("Range", "bytes=1048576-1052671")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.bytes().await.unwrap().as_ref(), vec![0x91; 4096]);
    let r = f
        .client
        .get(format!("{}/download/{}", f.url, t.id))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    drop(r);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_ne!(f.s.lock().transfers[&t.id].info.phase, "completed");
    let id = f.offer(&cookie, "cut.bin", 1024).await;
    f.s.receive(&id, true).unwrap();
    let addr = f.url.strip_prefix("http://").unwrap();
    let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
    socket.write_all(format!("PUT /api/uploads/{id}/block?offset=0 HTTP/1.1\r\nHost: {addr}\r\nCookie: {cookie}\r\nX-WinDrop: 1\r\nX-Block-Sha256: {}\r\nContent-Length: 1024\r\n\r\nabc",files::digest(b"abc")).as_bytes()).await.unwrap();
    drop(socket);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(f.s.lock().transfers[&id].info.done, 0);
    f.s.cancel(&id).unwrap();
    assert_eq!(
        f.block(&cookie, &id, 0, vec![1; files::BLOCK_SIZE + 1], None)
            .await
            .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn https_works_with_explicit_trust_and_rejects_untrusted_certificate() {
    let dir = tempfile::tempdir().unwrap();
    let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let cert_path = dir.path().join("cert.pem");
    let key_path = dir.path().join("key.pem");
    std::fs::write(&cert_path, cert.cert.pem()).unwrap();
    std::fs::write(&key_path, cert.key_pair.serialize_pem()).unwrap();
    let s = DirectTransport::new(dir.path().join("data"), dir.path().join("received"));
    let mut settings = s.snapshot().unwrap().settings;
    settings.tls_cert = Some(cert_path);
    settings.tls_key = Some(key_path);
    s.configure(settings).unwrap();
    // Stop while real asynchronous PEM reads are pending. No late listener may survive.
    let reserved = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = reserved.local_addr().unwrap().port();
    drop(reserved);
    let (starting, ()) = tokio::join!(s.start("127.0.0.1".into(), port, false), async {
        while !s.lock().running {
            tokio::task::yield_now().await;
        }
        s.stop();
    });
    assert!(starting.is_err());
    assert!(!s.snapshot().unwrap().running);
    assert!(tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .is_err());
    let mut settings = s.snapshot().unwrap().settings;
    settings.hostname = "127.0.0.2".into();
    s.configure(settings.clone()).unwrap();
    assert!(s
        .start("127.0.0.1".into(), port, false)
        .await
        .err()
        .unwrap()
        .contains("Certificado HTTPS no verificable"));
    assert!(!s.snapshot().unwrap().running);
    settings.hostname.clear();
    s.configure(settings).unwrap();
    assert!(s.start("127.0.0.1".into(), 0, false).await.is_err());
    let snapshot = s.snapshot().unwrap();
    assert!(!snapshot.running);
    assert!(snapshot.url.is_none());
    assert!(snapshot.qr_svg.is_none());
}

#[tokio::test]
async fn https_serves_with_a_valid_chain_and_rejects_bad_identity_or_key() {
    use rustls::{
        pki_types::{pem::PemObject, CertificateDer, UnixTime},
        RootCertStore,
    };
    let mut ca_params = rcgen::CertificateParams::default();
    ca_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let ca_key = rcgen::KeyPair::generate().unwrap();
    let ca = ca_params.self_signed(&ca_key).unwrap();
    let key = rcgen::KeyPair::generate().unwrap();
    let cert = rcgen::CertificateParams::new(vec!["127.0.0.1".into()])
        .unwrap()
        .signed_by(&key, &ca, &ca_key)
        .unwrap();
    let pem = cert.pem();
    let key = key.serialize_pem();
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(ca.pem().as_bytes()).unwrap())
        .unwrap();
    let configure = |host, key: &str, time| {
        super::tls::configure(pem.as_bytes(), key.as_bytes(), host, roots.clone(), time)
    };
    let now = UnixTime::now();
    assert!(configure("127.0.0.2", &key, now).is_err());
    assert!(configure("127.0.0.1", &ca_key.serialize_pem(), now).is_err());
    assert!(configure(
        "127.0.0.1",
        &key,
        UnixTime::since_unix_epoch(Duration::from_secs(90_000_000_000))
    )
    .is_err());
    let tls = configure("127.0.0.1", &key, now).unwrap().config;
    let mut der = cert.der().to_vec();
    let last = der.len() - 1;
    der[last] ^= 1;
    let malformed = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----",
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, der)
    );
    assert!(super::tls::configure(
        malformed.as_bytes(),
        key.as_bytes(),
        "127.0.0.1",
        roots,
        now
    )
    .is_err());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(
        axum_server::from_tcp_rustls(listener, tls).serve(
            axum::Router::new()
                .route("/", axum::routing::get(|| async { "WinDrop Direct" }))
                .into_make_service(),
        ),
    );
    assert!(Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(&url)
        .send()
        .await
        .is_err());
    let trusted = Client::builder()
        .no_proxy()
        .add_root_certificate(reqwest::Certificate::from_pem(ca.pem().as_bytes()).unwrap())
        .build()
        .unwrap();
    let r = trusted.get(url).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(r.text().await.unwrap().contains("WinDrop Direct"));
    server.abort();
}

#[tokio::test]
async fn https_hides_qr_when_dns_or_certificate_expires() {
    let f = Fixture::new().await;
    let a = Ipv4Addr::LOCALHOST;
    assert!(super::tls::resolves_to("127.0.0.1", a).await.is_ok());
    assert!(super::tls::resolves_to("127.0.0.2", a).await.is_err());
    f.s.lock().tls_dns_ready = false;
    assert!(f.s.snapshot().unwrap().url.is_none());
    assert!(f.s.rotate().is_err());
    {
        let mut c = f.s.lock();
        c.tls_dns_ready = true;
        c.tls_not_after = Some(now());
    }
    assert!(f.s.snapshot().unwrap().url.is_none());
    assert!(f.s.rotate().is_err());
    f.s.lock().tls_not_after = Some(now() + 2 * PAIR_TTL);
    f.s.rotate().unwrap();
    assert!(f.s.snapshot().unwrap().qr_svg.is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_operation_rate_and_storage_limits_and_server_shutdown() {
    let f = Fixture::new().await;
    let mut cookie = String::new();
    for _ in 0..8 {
        let (_, c) = f.approved().await;
        cookie = c;
    }
    f.s.rotate().unwrap();
    let token = f.s.lock().pair_token.clone();
    assert_eq!(
        f.client
            .post(format!("{}/api/pair", f.url))
            .header("x-windrop", "1")
            .json(&json!({"token":token,"name":"ninth"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    for index in 0..64 {
        f.offer(&cookie, &format!("request-{index}.bin"), 1).await;
    }
    assert_eq!(
        f.client
            .post(format!("{}/api/uploads", f.url))
            .header("x-windrop", "1")
            .header("cookie", &cookie)
            .json(&json!({"name":"seventeenth","size":1}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    let quota = Fixture::new().await;
    let (_, cookie) = quota.approved().await;
    quota.s.lock().settings.quota_bytes = 10;
    quota.offer(&cookie, "reserved.bin", 6).await;
    assert_eq!(
        quota
            .client
            .post(format!("{}/api/uploads", quota.url))
            .header("x-windrop", "1")
            .header("cookie", &cookie)
            .json(&json!({"name":"over-quota.bin","size":5}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::INSUFFICIENT_STORAGE
    );
    quota.s.lock().settings.quota_bytes = 0;
    // Large metadata requires no buffer allocation and has no Native 16-GiB cap.
    let id = quota
        .offer(&cookie, "twenty-gib.bin", 20 * 1024 * 1024 * 1024 + 17)
        .await;
    quota.s.receive(&id, false).unwrap();
    let rate = Fixture::new().await;
    for _ in 0..10 {
        assert_eq!(
            rate.client
                .post(format!("{}/api/pair", rate.url))
                .header("x-windrop", "1")
                .json(&json!({"token":"0".repeat(64),"name":"invalid"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        rate.client
            .post(format!("{}/api/pair", rate.url))
            .header("x-windrop", "1")
            .json(&json!({"token":"0".repeat(64),"name":"invalid"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    let address = quota.url.strip_prefix("http://").unwrap().to_string();
    quota.s.stop();
    let mut closed = false;
    for _ in 0..60 {
        if tokio::net::TcpStream::connect(&address).await.is_err() {
            closed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(closed, "Stopped server still accepts TCP connections");
}
