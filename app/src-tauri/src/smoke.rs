// smoke: 환경변수로만 켜지는 스모크 모드 설정 읽기·표식 JSON 쓰기(release R8).
// 데이터 폴더·피드 덮어쓰기 값은 boot 가 storage·update 에 넘긴다(두 모듈은 smoke 를 모름).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State, Url};

use crate::error::{AppError, ErrorCode};
use crate::storage;

/// 스모크 정상 종료 코드(R8).
const EXIT_OK: i32 = 0;
/// smoke_ready 의 screen 길이 상한(문자 수). 넘으면 표식에 쓰지 않는다.
const SCREEN_MAX_CHARS: usize = 64;

/// 화면 준비 표식 뒤 할 일.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Exit,
    /// HOLD: 두 번째 실행을 기다린다.
    Wait,
    /// AUTO_UPDATE: 업데이트가 있어 "지금 재시작"을 자동 선택한다.
    Install,
}

/// 환경변수에서 읽은 설정. 변수 목록은 **v0.1.0 바이너리에 굳는 계약** — 추가만(R8).
#[derive(Debug, PartialEq, Eq)]
struct SmokeConfig {
    out: PathBuf,
    hold: bool,
    data_dir: Option<PathBuf>,
    update_url: Option<String>,
    auto_update: bool,
}

impl SmokeConfig {
    /// `POPEDITOR_SMOKE_OUT` 이 비어 있지 않을 때만 스모크 모드다.
    fn from_vars(get: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let set = |k: &str| get(k).filter(|v| !v.is_empty());
        let flag = |k: &str| set(k).is_some_and(|v| v == "1");
        Some(Self {
            out: set("POPEDITOR_SMOKE_OUT")?.into(),
            hold: flag("POPEDITOR_SMOKE_HOLD"),
            data_dir: set("POPEDITOR_SMOKE_DATA_DIR").map(PathBuf::from),
            update_url: set("POPEDITOR_SMOKE_UPDATE_URL").map(|v| v.to_string_lossy().into_owned()),
            auto_update: flag("POPEDITOR_SMOKE_AUTO_UPDATE"),
        })
    }
}

/// 표식 JSON(R8). **v0.1.0 바이너리에 굳는 계약** — 필드는 추가만(삭제·의미 변경 금지).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Marker {
    v: u8,
    version: &'static str,
    screen: Option<String>,
    data_dir: Option<String>,
    data_dir_exists: bool,
    update: Option<String>,
    error: Option<&'static str>,
    second_instance: bool,
}

struct Progress {
    marker: Marker,
    /// 화면이 smoke_ready 를 불렀는가. 그 전에는 표식을 쓰지 않는다(데이터 폴더 실패 제외).
    ready: bool,
}

/// 스모크 모드 상태. boot 가 `Option<Smoke>` 로 manage 한다(None = 일반 모드).
pub(crate) struct Smoke {
    config: SmokeConfig,
    progress: Mutex<Progress>,
    /// AUTO_UPDATE 설치 시작. boot 가 update 설치로 잇는다(smoke 는 update 를 모름).
    auto_install: fn(&AppHandle),
}

impl Smoke {
    pub(crate) fn from_env(auto_install: fn(&AppHandle)) -> Option<Self> {
        let config = SmokeConfig::from_vars(|k| std::env::var_os(k))?;
        let smoke = Self::new(config, auto_install);
        let c = &smoke.config;
        let update_url = c.update_url.as_deref().map(origin);
        log::info!(target: "smoke", "smoke mode on out={} hold={} data_dir={:?} update_url={:?} auto_update={}",
            c.out.display(), c.hold, c.data_dir, update_url, c.auto_update);
        Some(smoke)
    }

    fn new(config: SmokeConfig, auto_install: fn(&AppHandle)) -> Self {
        let marker = Marker {
            v: 1,
            version: env!("CARGO_PKG_VERSION"),
            screen: None,
            data_dir: None,
            data_dir_exists: false,
            update: None,
            error: None,
            second_instance: false,
        };
        Self {
            config,
            progress: Mutex::new(Progress {
                marker,
                ready: false,
            }),
            auto_install,
        }
    }

    /// `POPEDITOR_SMOKE_DATA_DIR` 덮어쓰기 값(boot 가 storage::init 에 넘김).
    pub(crate) fn data_dir_override(&self) -> Option<PathBuf> {
        self.config.data_dir.clone()
    }

    /// `POPEDITOR_SMOKE_UPDATE_URL` 덮어쓰기 값(boot 가 update 에 넘김).
    pub(crate) fn update_url_override(&self) -> Option<String> {
        self.config.update_url.clone()
    }

    /// AUTO_UPDATE: 서명 검증을 통과해 설치를 시작한다(update=installing). 종료는 설치 쪽이 한다.
    pub(crate) fn update_installing(&self) {
        let mut p = self.lock();
        p.marker.update = Some("installing".to_owned());
        self.write(&p.marker);
    }

    /// AUTO_UPDATE 설치 실패 표식 뒤 종료 0.
    pub(crate) fn update_failed<R: Runtime>(&self, app: &AppHandle<R>, code: ErrorCode) {
        self.record_update_failure(code);
        exit(app);
    }

    /// 서명 실패는 update=E_UPDATE_VERIFY(R8), 그 밖은 update 를 그대로 두고 error=<코드>.
    fn record_update_failure(&self, code: ErrorCode) {
        let mut p = self.lock();
        if code == ErrorCode::UpdateVerify {
            p.marker.update = Some(code.as_str().to_owned());
        } else {
            p.marker.error = Some(code.as_str());
        }
        self.write(&p.marker);
    }

    pub(crate) fn data_dir_ready(&self, dir: &Path) {
        let mut p = self.lock();
        p.marker.data_dir = Some(dir.display().to_string());
        p.marker.data_dir_exists = dir.is_dir();
    }

    /// 데이터 폴더 실패: 표식(error=E_DATA_DIR, dataDirExists=false)을 바로 쓴다. 종료는 boot 가 한다.
    pub(crate) fn data_dir_failed(&self) {
        let mut p = self.lock();
        p.marker.data_dir = self
            .config
            .data_dir
            .as_ref()
            .map(|d| d.display().to_string());
        p.marker.data_dir_exists = false;
        p.marker.error = Some(ErrorCode::DataDir.as_str());
        self.write(&p.marker);
    }

    /// 화면 준비 표식을 쓰고 다음 할 일을 돌려준다. 규약 밖 screen·update 값은 표식에 쓰지 않는다.
    fn ready(&self, screen: String, update: String) -> Next {
        let screen = valid_screen(screen);
        let update = valid_update(update);
        let install = self.config.auto_update
            && update
                .as_deref()
                .is_some_and(|u| u.starts_with("available:"));
        let mut p = self.lock();
        p.marker.screen = screen;
        p.marker.update = update;
        p.ready = true;
        self.write(&p.marker);
        if install {
            log::info!(target: "smoke", "auto update install requested");
            Next::Install
        } else if !self.config.hold || p.marker.second_instance {
            Next::Exit
        } else {
            Next::Wait
        }
    }

    /// 두 번째 실행 신호. 화면 준비 뒤면 표식을 갱신하고, HOLD 대기 중이면 종료해야 하므로 true.
    fn second_instance(&self) -> bool {
        let mut p = self.lock();
        p.marker.second_instance = true;
        if !p.ready {
            return false;
        }
        self.write(&p.marker);
        self.config.hold
    }

    fn lock(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 표식 경로에 못 쓰면 로그만 남긴다(R8: 스모크 스크립트가 표식 없음으로 실패를 본다).
    fn write(&self, marker: &Marker) {
        let bytes = serde_json::to_vec_pretty(marker).expect("smoke marker serializes");
        let out = &self.config.out;
        match storage::write_atomic(out, &bytes) {
            Ok(()) => log::debug!(target: "smoke", "marker written path={}", out.display()),
            Err(e) => {
                log::error!(target: "smoke", "marker write failed path={} kind={:?} err={e}", out.display(), e.kind())
            }
        }
    }
}

/// 화면 shell 이 첫 렌더 + 업데이트 확인 뒤 부른다. 일반 모드면 아무것도 안 한다(R8).
#[tauri::command]
pub(crate) fn smoke_ready(
    app: AppHandle,
    smoke: State<'_, Option<Smoke>>,
    screen: String,
    update: String,
) -> Result<(), AppError> {
    if let Some(smoke) = smoke.inner() {
        match smoke.ready(screen, update) {
            Next::Exit => exit(&app),
            Next::Install => (smoke.auto_install)(&app),
            Next::Wait => {}
        }
    }
    Ok(())
}

fn valid_screen(screen: String) -> Option<String> {
    let chars = screen.chars().count();
    if chars <= SCREEN_MAX_CHARS {
        return Some(screen);
    }
    log::warn!(target: "smoke", "smoke_ready screen ignored, too long chars={chars}");
    None
}

/// R8 표식 update 값: none | failed | available:<semver> | E_UPDATE_VERIFY | installing.
fn valid_update(update: String) -> Option<String> {
    let ok = matches!(
        update.as_str(),
        "none" | "failed" | "E_UPDATE_VERIFY" | "installing"
    ) || update.strip_prefix("available:").is_some_and(is_semver);
    if ok {
        return Some(update);
    }
    log::warn!(target: "smoke", "smoke_ready update ignored, not an R8 value len={}", update.len());
    None
}

/// `x.y.z`(숫자) + 선택 `-pre`·`+build`(영숫자·`.`·`-`·`+`).
fn is_semver(v: &str) -> bool {
    let (core, rest) = v.split_at(v.find(['-', '+']).unwrap_or(v.len()));
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-+.".contains(&b))
}

/// 로그용: URL 의 scheme+host 만.
fn origin(raw: &str) -> String {
    Url::parse(raw).map_or_else(
        |_| "invalid".to_owned(),
        |u| format!("{}://{}", u.scheme(), u.host_str().unwrap_or("")),
    )
}

/// single-instance 콜백에서 부른다. HOLD 대기 중이면 secondInstance=true 표식 뒤 종료(T1.5).
pub(crate) fn on_second_instance<R: Runtime>(app: &AppHandle<R>) {
    // setup 전(아직 manage 전)에 신호가 오면 상태가 없다 = 기록할 표식도 없음.
    let Some(state) = app.try_state::<Option<Smoke>>() else {
        return;
    };
    if state.as_ref().is_some_and(Smoke::second_instance) {
        exit(app);
    }
}

fn exit<R: Runtime>(app: &AppHandle<R>) {
    log::info!(target: "smoke", "smoke exit code={EXIT_OK}");
    log::logger().flush();
    app.exit(EXIT_OK);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config(vars: &[(&str, &str)]) -> Option<SmokeConfig> {
        let map: HashMap<&str, &str> = vars.iter().copied().collect();
        SmokeConfig::from_vars(|k| map.get(k).map(OsString::from))
    }

    fn smoke(name: &str, hold: bool) -> (Smoke, PathBuf) {
        let out = std::env::temp_dir().join(format!(
            "popeditor-smoke-{}-{name}.json",
            std::process::id()
        ));
        if out.exists() {
            std::fs::remove_file(&out).expect("clear stale marker");
        }
        let mut c = config(&[("POPEDITOR_SMOKE_OUT", "x")]).unwrap();
        c.out = out.clone();
        c.hold = hold;
        (Smoke::new(c, |_| {}), out)
    }

    fn read(out: &PathBuf) -> serde_json::Value {
        let v = serde_json::from_slice(&std::fs::read(out).expect("marker exists")).unwrap();
        std::fs::remove_file(out).unwrap();
        v
    }

    #[test]
    fn off_without_out_or_empty_out() {
        assert_eq!(config(&[]), None);
        assert_eq!(config(&[("POPEDITOR_SMOKE_OUT", "")]), None);
    }

    #[test]
    fn reads_all_vars() {
        let c = config(&[
            ("POPEDITOR_SMOKE_OUT", "/t/m.json"),
            ("POPEDITOR_SMOKE_HOLD", "1"),
            ("POPEDITOR_SMOKE_DATA_DIR", "/t/data"),
            (
                "POPEDITOR_SMOKE_UPDATE_URL",
                "https://127.0.0.1:9/latest.json",
            ),
            ("POPEDITOR_SMOKE_AUTO_UPDATE", "0"),
        ])
        .unwrap();
        assert_eq!(
            c,
            SmokeConfig {
                out: "/t/m.json".into(),
                hold: true,
                data_dir: Some("/t/data".into()),
                update_url: Some("https://127.0.0.1:9/latest.json".into()),
                auto_update: false,
            }
        );
    }

    /// T1.1: 표식 필드 이름·값이 R8 계약 그대로.
    #[test]
    fn ready_writes_r8_marker_and_exits() {
        let (s, out) = smoke("ready", false);
        s.data_dir_ready(&std::env::temp_dir());
        assert_eq!(s.ready("home".into(), "failed".into()), Next::Exit);
        let m = read(&out);
        assert_eq!(
            m,
            serde_json::json!({
                "v": 1, "version": env!("CARGO_PKG_VERSION"), "screen": "home",
                "dataDir": std::env::temp_dir().display().to_string(), "dataDirExists": true,
                "update": "failed", "error": null, "secondInstance": false,
            })
        );
    }

    /// T1.2: 데이터 폴더 실패 표식.
    #[test]
    fn data_dir_failure_marker() {
        let (s, out) = smoke("datadir", false);
        s.data_dir_failed();
        let m = read(&out);
        assert_eq!(m["error"], "E_DATA_DIR");
        assert_eq!(m["dataDirExists"], false);
        assert_eq!(m["screen"], serde_json::Value::Null);
    }

    /// D6-1: 락 포이즌 뒤에도 표식을 쓴다(`expect` 대신 `into_inner`).
    #[test]
    fn marker_still_written_after_lock_poison() {
        let (s, out) = smoke("poison", false);
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = s.lock();
            panic!("poison smoke progress lock");
        }));
        assert!(poisoned.is_err());
        s.data_dir_failed();
        assert_eq!(read(&out)["error"], "E_DATA_DIR");
    }

    /// T1.5: HOLD 면 준비 뒤 기다렸다가 두 번째 실행에서 secondInstance=true 후 종료.
    #[test]
    fn hold_waits_for_second_instance() {
        let (s, out) = smoke("hold", true);
        assert_eq!(s.ready("home".into(), "none".into()), Next::Wait);
        assert_eq!(read(&out)["secondInstance"], false);
        assert!(s.second_instance());
        assert_eq!(read(&out)["secondInstance"], true);
    }

    #[test]
    fn second_instance_before_ready_is_recorded_at_ready() {
        let (s, out) = smoke("early", true);
        assert!(!s.second_instance());
        assert!(!out.exists());
        assert_eq!(s.ready("home".into(), "none".into()), Next::Exit);
        assert_eq!(read(&out)["secondInstance"], true);
    }

    /// T1.4: AUTO_UPDATE + available 이면 설치 경로, 서명 실패는 update=E_UPDATE_VERIFY.
    #[test]
    fn auto_update_installs_and_records_verify_failure() {
        let (mut s, out) = smoke("auto", false);
        s.config.auto_update = true;
        let next = s.ready("home".into(), "available:99.0.0".into());
        assert_eq!(next, Next::Install);
        assert_eq!(read(&out)["update"], "available:99.0.0");
        s.record_update_failure(ErrorCode::UpdateVerify);
        let m = read(&out);
        assert_eq!(m["update"], "E_UPDATE_VERIFY");
        assert!(m["error"].is_null());
        s.record_update_failure(ErrorCode::UpdateDownload);
        assert_eq!(read(&out)["error"], "E_UPDATE_DOWNLOAD");
        s.update_installing();
        assert_eq!(read(&out)["update"], "installing");
    }

    #[test]
    fn auto_update_off_or_no_update_does_not_install() {
        let (s, out) = smoke("noauto", false);
        assert_eq!(s.ready("home".into(), "available:1.0.0".into()), Next::Exit);
        read(&out);
        let (mut s, out) = smoke("auto-none", false);
        s.config.auto_update = true;
        assert_eq!(s.ready("home".into(), "none".into()), Next::Exit);
        read(&out);
    }

    #[test]
    fn values_outside_r8_contract_are_not_written() {
        let (s, out) = smoke("invalid", false);
        let next = s.ready("x".repeat(65), "available:latest".into());
        assert_eq!(next, Next::Exit);
        let m = read(&out);
        assert!(m["screen"].is_null() && m["update"].is_null());
        assert_eq!(valid_screen("가".repeat(64)), Some("가".repeat(64)));
        let ok = "none failed E_UPDATE_VERIFY installing available:0.0.1 available:1.2.3-rc.1+b5";
        for v in ok.split(' ') {
            assert_eq!(valid_update(v.into()).as_deref(), Some(v));
        }
        let bad =
            ",None,available:,available:1.2,available:1.x.3,available:1.2.3 ,E_UPDATE_DOWNLOAD";
        for v in bad.split(',') {
            assert_eq!(valid_update(v.into()), None, "{v:?}");
        }
    }

    #[test]
    fn origin_keeps_scheme_and_host_only() {
        let url = "https://raw.example.com/a/feed.json?t=1";
        assert_eq!(origin(url), "https://raw.example.com");
        assert_eq!(origin("not a url"), "invalid");
    }
}
