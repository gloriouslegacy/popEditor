// update: 업데이트 확인·설치 명령과 updater 오류 → 코드 매핑(release R4).
// smoke 를 모른다 — 피드 덮어쓰기 값과 스모크 자동 설치 연결은 boot 가 한다.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Runtime, State, Url};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

use crate::error::{AppError, ErrorCode};

/// 확인·내려받기 요청 타임아웃(R4). 재시도 없음 — 다음 실행 때 다시 확인한다.
const TIMEOUT: Duration = Duration::from_secs(15);

/// `update_check` 결과. 직렬화 = `{ "status": "none" | "available" (+ "version") | "failed" }`.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub(crate) enum UpdateCheck {
    None,
    Available { version: String },
    Failed,
}

/// boot 가 manage 한다. 확인 결과(Update)는 install 이 다시 쓴다.
pub(crate) struct UpdateState {
    /// 피드 덮어쓰기(boot 가 넘김). None 이면 tauri.conf.json 의 엔드포인트.
    endpoint: Option<String>,
    pending: Mutex<Option<Update>>,
}

impl UpdateState {
    pub(crate) fn new(endpoint: Option<String>) -> Self {
        Self {
            endpoint,
            pending: Mutex::new(None),
        }
    }

    fn pending(&self) -> MutexGuard<'_, Option<Update>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 화면 shell 이 첫 렌더 뒤 부른다. 네트워크·파싱 실패는 Err 가 아니라 `failed` + 로그(R4).
#[tauri::command]
pub(crate) async fn update_check<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, UpdateState>,
) -> Result<UpdateCheck, AppError> {
    let start = Instant::now();
    let found = fetch(&app, state.endpoint.as_deref()).await;
    let ms = start.elapsed().as_millis();
    let feed = feed_label(state.endpoint.as_deref());
    Ok(match found {
        Ok(None) => {
            log::info!(target: "update", "check result=none feed={feed} elapsed_ms={ms}");
            UpdateCheck::None
        }
        Ok(Some(update)) => {
            let version = update.version.clone();
            log::info!(target: "update", "check result=available version={version} feed={feed} elapsed_ms={ms}");
            *state.pending() = Some(update);
            UpdateCheck::Available { version }
        }
        Err(e) => {
            let status = http_status(&e);
            log::warn!(target: "update", "check result=failed http_status={status} feed={feed} elapsed_ms={ms} err={e}");
            UpdateCheck::Failed
        }
    })
}

/// "지금 재시작". Ok 면 설치·재시작(돌아오지 않음), 실패 = E_UPDATE_VERIFY | E_UPDATE_DOWNLOAD.
#[tauri::command]
pub(crate) async fn update_install<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, UpdateState>,
) -> Result<(), AppError> {
    install(&app, &state, || {})
        .await
        .map_err(|code| AppError::new(code, &[]))
}

/// 내려받기·서명 검증 → `on_installing` → 설치 → 재시작. 확인 결과가 없으면 다시 확인한다.
pub(crate) async fn install<R: Runtime>(
    app: &AppHandle<R>,
    state: &UpdateState,
    on_installing: impl FnOnce(),
) -> Result<(), ErrorCode> {
    let start = Instant::now();
    let fail = |e: UpdaterError| {
        let code = error_code(&e);
        let ms = start.elapsed().as_millis();
        log::error!(target: "update", "install result={} elapsed_ms={ms} err={e}", code.as_str());
        code
    };
    let (update, bytes) = download(app, state).await.map_err(fail)?;
    let ms = start.elapsed().as_millis();
    log::info!(target: "update", "install start version={} elapsed_ms={ms}", update.version);
    on_installing();
    install_after_flush(log::logger(), || update.install(bytes)).map_err(fail)?;
    log::info!(target: "update", "install done, restarting");
    log::logger().flush();
    app.restart()
}

/// Windows 는 install 이 NSIS(passive)를 띄우고 프로세스를 끝내 그 뒤 줄이 돌지 않는다 — 로그를 먼저 디스크로 내린다.
fn install_after_flush<T>(logger: &dyn log::Log, install: impl FnOnce() -> T) -> T {
    logger.flush();
    install()
}

async fn download<R: Runtime>(
    app: &AppHandle<R>,
    state: &UpdateState,
) -> Result<(Update, Vec<u8>), UpdaterError> {
    let cached = state.pending().take();
    let update = match cached {
        Some(update) => update,
        None => fetch(app, state.endpoint.as_deref())
            .await?
            .ok_or(UpdaterError::ReleaseNotFound)?,
    };
    let bytes = update.download(|_, _| {}, || {}).await?;
    Ok((update, bytes))
}

/// 공개키 검증은 덮어쓰기와 무관하게 tauri.conf.json 의 pubkey 그대로다(R8 보안).
async fn fetch<R: Runtime>(
    app: &AppHandle<R>,
    endpoint: Option<&str>,
) -> Result<Option<Update>, UpdaterError> {
    let mut builder = app.updater_builder().timeout(TIMEOUT);
    if let Some(raw) = endpoint {
        builder = builder.endpoints(vec![override_url(raw)?])?;
    }
    builder.build()?.check().await
}

/// 피드 덮어쓰기는 https 만 허용한다(그 밖이면 확인 실패).
fn override_url(raw: &str) -> Result<Url, UpdaterError> {
    let url = Url::parse(raw)?;
    if url.scheme() == "https" {
        Ok(url)
    } else {
        Err(UpdaterError::InsecureTransportProtocol)
    }
}

/// 로그용 피드 표시: 기본이면 `default`, 덮어쓰기면 scheme+host 만.
fn feed_label(endpoint: Option<&str>) -> String {
    endpoint.map_or_else(
        || "default".to_owned(),
        |raw| {
            Url::parse(raw).map_or_else(
                |_| "invalid".to_owned(),
                |u| format!("{}://{}", u.scheme(), u.host_str().unwrap_or("")),
            )
        },
    )
}

fn http_status(e: &UpdaterError) -> String {
    match e {
        UpdaterError::Reqwest(r) => r.status().map(|s| s.as_u16().to_string()),
        _ => None,
    }
    .unwrap_or_else(|| "none".to_owned())
}

/// updater 오류 → 화면 코드. 서명(minisign·서명 디코딩·서명된 버전) 문제는 E_UPDATE_VERIFY, 나머지는 E_UPDATE_DOWNLOAD.
fn error_code(e: &UpdaterError) -> ErrorCode {
    match e {
        UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_)
        | UpdaterError::SignedVersionMismatch { .. }
        | UpdaterError::MissingSignedVersion => ErrorCode::UpdateVerify,
        _ => ErrorCode::UpdateDownload,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signature_errors_map_to_verify() {
        let errors = [
            UpdaterError::SignatureUtf8("sig".into()),
            UpdaterError::SignedVersionMismatch {
                signed: "1.0.0".into(),
                announced: "99.0.0".into(),
            },
            UpdaterError::MissingSignedVersion,
        ];
        for e in &errors {
            assert_eq!(error_code(e), ErrorCode::UpdateVerify, "{e}");
        }
    }

    #[test]
    fn other_errors_map_to_download() {
        let errors = [
            UpdaterError::Network("Download request failed with status: 404".into()),
            UpdaterError::ReleaseNotFound,
            UpdaterError::Io(std::io::Error::other("disk full")),
            UpdaterError::TargetNotFound("linux-x86_64".into()),
            UpdaterError::InsecureTransportProtocol,
        ];
        for e in &errors {
            assert_eq!(error_code(e), ErrorCode::UpdateDownload, "{e}");
        }
    }

    /// D6-1: 락 포이즌 뒤에도 확인 결과 칸을 쓴다(`expect` 대신 `into_inner`).
    #[test]
    fn pending_recovers_after_lock_poison() {
        let state = UpdateState::new(None);
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = state.pending();
            panic!("poison update pending lock");
        }));
        assert!(poisoned.is_err());
        assert!(state.pending().is_none());
    }

    #[test]
    fn check_result_wire_shape_matches_ipc_contract() {
        let json = |c: UpdateCheck| serde_json::to_value(c).expect("serializes");
        assert_eq!(json(UpdateCheck::None), json!({ "status": "none" }));
        assert_eq!(json(UpdateCheck::Failed), json!({ "status": "failed" }));
        assert_eq!(
            json(UpdateCheck::Available {
                version: "1.2.3".into()
            }),
            json!({ "status": "available", "version": "1.2.3" })
        );
    }

    #[test]
    fn override_url_allows_only_https() {
        assert!(override_url("https://127.0.0.1:9/latest.json").is_ok());
        assert!(matches!(
            override_url("http://example.com/latest.json"),
            Err(UpdaterError::InsecureTransportProtocol)
        ));
        assert!(matches!(
            override_url("file:///tmp/latest.json"),
            Err(UpdaterError::InsecureTransportProtocol)
        ));
        assert!(matches!(
            override_url("not a url"),
            Err(UpdaterError::UrlParse(_))
        ));
    }

    #[test]
    fn install_runs_after_log_flush() {
        use std::sync::atomic::{AtomicBool, Ordering};
        struct Recorder(AtomicBool);
        impl log::Log for Recorder {
            fn enabled(&self, _: &log::Metadata) -> bool {
                false
            }
            fn log(&self, _: &log::Record) {}
            fn flush(&self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let logger = Recorder(AtomicBool::new(false));
        assert!(install_after_flush(&logger, || logger
            .0
            .load(Ordering::SeqCst)));
    }

    #[test]
    fn feed_label_keeps_scheme_and_host_only() {
        assert_eq!(feed_label(None), "default");
        assert_eq!(
            feed_label(Some("https://raw.example.com/a/b/feed.json?t=1")),
            "https://raw.example.com"
        );
        assert_eq!(feed_label(Some("::")), "invalid");
    }
}
