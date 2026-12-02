//! A native folder selection binds one local project to a read-only supervisor snapshot.
use super::{bad_request, not_found, reject_if_moving, ApiError, ApiResult, AppState, Store};
use anyhow::{bail, ensure, Context, Result};
use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path as FsPath, PathBuf},
};

const STATE_LIMIT: u64 = 32 * 1024 * 1024;
const BINDING_LIMIT: u64 = 64 * 1024;

pub(super) fn routes(local: bool) -> Router<AppState> {
    let route = if local {
        get(status).post(status)
    } else {
        let forbidden = || async {
            ApiError(
                StatusCode::FORBIDDEN,
                "Batch status is only available on the local dashboard.".into(),
            )
        };
        get(forbidden).post(forbidden)
    };
    Router::new().route("/api/projects/{id}/batch-status", route)
}

async fn status(
    State(s): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Result<
    (
        [(header::HeaderName, HeaderValue); 1],
        Json<serde_json::Value>,
    ),
    ApiError,
> {
    if !identifier(&id) || req.uri().query().is_some() {
        return Err(bad_request(
            "Batch status takes only the project ID; do not send a path.",
        ));
    }
    let select = req.method() == Method::POST;
    axum::body::to_bytes(req.into_body(), 0)
        .await
        .map_err(|_| bad_request("Batch status requires an empty request body."))?;
    let lease = s.project_lifecycle.admit(&id).ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "Project deletion is in progress.".into(),
        )
    })?;
    reject_if_moving(&s)?;
    let body = tokio::task::spawn_blocking(move || -> ApiResult {
        let _lease = lease;
        let store = Store::open_read_only(crate::store::data_dir())?;
        store
            .get_local_project(&id)?
            .ok_or_else(|| not_found("project"))?;
        let data =
            fs::canonicalize(store.data_dir()).context("Cannot open the local data directory.")?;
        let picked = if select {
            crate::folder_picker::pick_batch_folder().map_err(bad_request)?
        } else {
            None
        };
        let batch = load_or_bind(&data, &id, picked.as_deref())
            .map_err(|e| bad_request(format!("{e:#}")))?;
        Ok(Json(json!({"batch": batch})))
    })
    .await
    .context("Batch status task failed.")??;
    Ok((
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        body,
    ))
}

fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Binding {
    project_id: String,
    directory: PathBuf,
}

fn load_or_bind(data: &FsPath, id: &str, selected: Option<&FsPath>) -> Result<Option<Batch>> {
    ensure!(identifier(id), "Invalid project ID.");
    let path = data.join(format!("batch-status-{id}.json"));
    if let Some(directory) = selected {
        let batch = read_snapshot(directory, id)?;
        let binding = Binding {
            project_id: id.into(),
            directory: directory.to_owned(),
        };
        let bytes = serde_json::to_vec(&binding)?;
        ensure!(
            bytes.len() as u64 <= BINDING_LIMIT,
            "The selected directory path is too long."
        );
        crate::local::git::atomic_write_with_mode(&path, &bytes, Some(0o600))
            .context("Cannot save the local batch association.")?;
        return Ok(Some(batch));
    }
    let file = match open_regular(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("Cannot open the local batch association."),
    };
    let binding: Binding = serde_json::from_slice(&bounded(file, BINDING_LIMIT)?)
        .context("Invalid local batch association.")?;
    ensure!(
        binding.project_id == id,
        "The saved batch association names a different project."
    );
    read_snapshot(&binding.directory, id).map(Some)
}

fn bounded(file: File, limit: u64) -> Result<Vec<u8>> {
    let metadata = file.metadata()?;
    ensure!(metadata.is_file(), "Expected a regular file.");
    ensure!(
        metadata.len() <= limit,
        "The file exceeds the {limit}-byte limit."
    );
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "The file exceeds the {limit}-byte limit."
    );
    Ok(bytes)
}

// Walk from the filesystem root: a previously selected directory or any ancestor can be replaced by a link.
#[cfg(unix)]
fn open_regular(path: &FsPath) -> io::Result<File> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::fs::MetadataExt,
        },
    };
    let mut parts = path.components().peekable();
    if parts.next() != Some(Component::RootDir) {
        return Err(io::Error::other("Expected an absolute batch path."));
    }
    let mut file = File::open("/")?;
    while let Some(part) = parts.next() {
        let Component::Normal(part) = part else {
            return Err(io::Error::other("Invalid batch path component."));
        };
        let name = CString::new(part.as_encoded_bytes())?;
        let flags = libc::O_RDONLY
            | libc::O_CLOEXEC
            | libc::O_NONBLOCK
            | libc::O_NOFOLLOW
            | if parts.peek().is_some() {
                libc::O_DIRECTORY
            } else {
                0
            };
        // SAFETY: both the parent descriptor and NUL-terminated name are live through openat.
        let fd = unsafe { libc::openat(file.as_raw_fd(), name.as_ptr(), flags) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: openat returned a new owned file descriptor.
        file = unsafe { File::from_raw_fd(fd) };
    }
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() > 1 {
        return Err(io::Error::other(
            "Expected a regular file, not a link or special file.",
        ));
    }
    Ok(file)
}

#[cfg(windows)]
fn open_regular(path: &FsPath) -> io::Result<File> {
    use std::{
        os::windows::fs::{MetadataExt, OpenOptionsExt},
        path::Prefix,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let mut parts = path.components().peekable();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(io::Error::other("Expected an absolute local drive path."));
    };
    if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        || parts.next() != Some(Component::RootDir)
    {
        return Err(io::Error::other("Expected an absolute local drive path."));
    }
    let mut cursor = PathBuf::from(prefix.as_os_str());
    cursor.push(r"\");
    let mut parents = Vec::new();
    while let Some(part) = parts.next() {
        let Component::Normal(part) = part else {
            return Err(io::Error::other("Invalid batch path component."));
        };
        cursor.push(part);
        // No delete sharing on parents prevents renames/junction substitution during the walk.
        let parent = parts.peek().is_some();
        let mut options = fs::OpenOptions::new();
        options
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS);
        if parent {
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        }
        let file = options.open(&cursor)?;
        let meta = file.metadata()?;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (parent && !meta.is_dir())
            || (!parent && !meta.is_file())
        {
            return Err(io::Error::other(
                "Batch paths cannot contain links or special files.",
            ));
        }
        if !parent {
            return Ok(file);
        }
        parents.push(file);
    }
    Err(io::Error::other("Expected a regular file."))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Batch {
    campaign_id: String,
    updated_at: String,
    target: u32,
    completed: u32,
    verified: u32,
    invalid: u32,
    blocked: Option<String>,
    last: Option<Round>,
    current: Option<Round>,
    next: Option<u32>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Round {
    number: u32,
    experiment_id: Option<String>,
    run_id: Option<String>,
    phase: String,
    evidence_status: Option<String>,
}

// BTreeMap's normal Deserialize discards duplicate keys; an ambiguous lane or round must not silently win.
fn unique_map<'de, D, T>(d: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Unique<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object with unique keys")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut a: A,
        ) -> Result<Self::Value, A::Error> {
            let mut map = BTreeMap::new();
            while let Some((k, v)) = a.next_entry()? {
                if map.insert(k, v).is_some() {
                    return Err(serde::de::Error::custom("duplicate batch entry"));
                }
            }
            Ok(map)
        }
    }
    d.deserialize_map(Unique(std::marker::PhantomData))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    schema_version: u32,
    campaign_id: String,
    updated_at: String,
    target_per_task: u32,
    #[serde(deserialize_with = "unique_map")]
    tasks: BTreeMap<String, Task>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    project_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    blocked: Option<String>,
    #[serde(deserialize_with = "unique_map")]
    rounds: BTreeMap<String, Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    phase: String,
    #[serde(deserialize_with = "Option::deserialize")]
    experiment_id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    run_id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    terminal: Option<Terminal>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Terminal {
    evidence_status: String,
}

fn read_snapshot(dir: &FsPath, id: &str) -> Result<Batch> {
    let file = open_regular(&dir.join("state.json"))
        .context("Cannot open state.json safely in the batch folder.")?;
    let bytes = bounded(file, STATE_LIMIT)?;
    // A parse error can quote fields from another project in this shared ledger.
    let s: Snapshot = serde_json::from_slice(&bytes).map_err(|e| {
        anyhow::anyhow!(
            "Invalid batch state.json at line {}, column {}.",
            e.line(),
            e.column()
        )
    })?;
    ensure!(s.schema_version == 1, "Unsupported batch schema version.");
    ensure!(
        identifier(&s.campaign_id) && s.target_per_task > 0,
        "Invalid batch campaign or target."
    );
    // The supervisor writes UTC with Python's ISO format (microseconds and +00:00).
    let utc = s
        .updated_at
        .strip_suffix("+00:00")
        .or_else(|| s.updated_at.strip_suffix('Z'))
        .context("Invalid batch UTC timestamp.")?;
    let bytes = utc.as_bytes();
    ensure!(
        (19..=29).contains(&bytes.len())
            && bytes[..19]
                .iter()
                .zip(b"0000-00-00T00:00:00")
                .all(|(&c, &mask)| if mask == b'0' {
                    c.is_ascii_digit()
                } else {
                    c == mask
                })
            && (bytes.len() == 19
                || (bytes.len() > 20
                    && bytes[19] == b'.'
                    && bytes[20..].iter().all(u8::is_ascii_digit))),
        "Invalid batch UTC timestamp."
    );
    let ms =
        crate::local::native_chats::parse_iso_ms(utc).context("Invalid batch UTC timestamp.")?;
    ensure!(
        crate::telemetry::iso8601_utc(ms).get(..19) == utc.get(..19),
        "Invalid batch UTC date or time."
    );
    let mut matching = s.tasks.into_values().filter(|t| t.project_id == id);
    let task = matching
        .next()
        .context("No batch task matches this project ID.")?;
    ensure!(
        matching.next().is_none(),
        "More than one batch task matches this project ID."
    );
    ensure!(
        task.blocked
            .as_deref()
            .is_none_or(|reason| !reason.trim().is_empty() && reason.len() <= 16 * 1024),
        "Invalid batch pause reason."
    );
    let mut batch = Batch {
        campaign_id: s.campaign_id,
        updated_at: s.updated_at,
        target: s.target_per_task,
        completed: 0,
        verified: 0,
        invalid: 0,
        blocked: task.blocked,
        last: None,
        current: None,
        next: None,
    };
    let mut ordered = BTreeMap::new();
    for (key, entry) in task.rounds {
        let n: u32 = key.parse().context("Invalid batch round number.")?;
        ensure!(
            n > 0 && n <= batch.target && key == n.to_string(),
            "Invalid batch round number."
        );
        ordered.insert(n, entry);
    }
    let mut latest = 0;
    for (number, r) in ordered {
        ensure!(
            number == latest + 1 && batch.current.is_none(),
            "Batch rounds are not one consecutive sequence."
        );
        latest = number;
        ensure!(
            r.experiment_id.as_deref().is_none_or(identifier)
                && r.run_id.as_deref().is_none_or(identifier),
            "Invalid batch experiment or run ID."
        );
        let settled = r.terminal.is_some();
        ensure!(
            settled == (r.phase == "settled"),
            "Batch round phase and terminal evidence disagree."
        );
        ensure!(identifier(&r.phase), "Invalid batch round phase.");
        let evidence_status = r.terminal.map(|t| t.evidence_status);
        let round = Round {
            number,
            experiment_id: r.experiment_id,
            run_id: r.run_id,
            phase: r.phase,
            evidence_status,
        };
        if settled {
            match round.evidence_status.as_deref() {
                Some("verified") => batch.verified += 1,
                Some("invalid") => batch.invalid += 1,
                _ => bail!("Unknown batch terminal evidence status."),
            }
            batch.completed += 1;
            batch.last = Some(round);
        } else {
            batch.current = Some(round);
        }
    }
    batch.next = (latest < batch.target).then(|| latest + 1);
    Ok(batch)
}

#[cfg(test)]
mod tests;
