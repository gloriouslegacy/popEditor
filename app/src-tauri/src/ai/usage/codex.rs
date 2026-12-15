// ai usage codex: Codex CLI 가 저장한 로그인 토큰으로 사용량을 조회한다(spec F13). CLI 파일은 읽기만 한다.
use super::{failure, model_name, percent, Failure, UsageWindow, WindowKind};
use crate::ai::http::usage::{self, Target, UsageFail};
use crate::redact;
use chrono::DateTime;
use popeditor_core::limits;
use serde::de::IgnoredAny;
use serde::Deserialize;
use serde_json::Value;
use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

/// 도는 토큰 조회는 하나뿐: 취소된 조회가 늦게 끝나며 새 조회가 쓰는 같은 토큰을 가림 목록에서 빼지 않게 한다.
static ONE: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq)]
pub(super) enum CodexUsage {
    Read {
        windows: Vec<UsageWindow>,
        /// `plan_type`. 제어·서식 문자를 뺀 40자.
        plan: Option<String>,
    },
    /// 쓸 토큰이 없거나 설정이 다른 서버를 가리켜 공식 `codex app-server` 로 읽어야 한다.
    NeedsAppServer,
    /// API 키 로그인이라 구독 사용량이 없다.
    NotSubscription,
}

/// 계정 지문과 결과. 지문은 계정 ID 를 읽었으면 조회가 실패해도 낸다.
pub(super) fn fetch(cancel: Arc<AtomicBool>) -> (Option<u64>, Result<CodexUsage, Failure>) {
    match home() {
        Ok(dir) => fetch_with(&dir, |auth| usage::get(Target::Codex, auth, &cancel)),
        Err(e) => (None, Err(e)),
    }
}

/// 토큰 조회와 app-server 조회가 함께 쓰는 Codex 폴더(절대 경로).
pub(super) fn home() -> Result<PathBuf, Failure> {
    codex_home(
        std::env::var_os("CODEX_HOME"),
        std::env::home_dir(),
        std::env::current_dir(),
    )
}

/// F13 가정 칸: 없거나 빈 값이면 `~/.codex`, 상대 경로는 `~` 로 시작해도 풀지 않고 앱 현재 폴더 기준.
/// app-server 는 임시 폴더에서 돌므로 상대 경로를 그대로 넘기면 다른 폴더가 된다.
pub(super) fn codex_home(
    codex_home: Option<OsString>,
    home: Option<PathBuf>,
    cwd: io::Result<PathBuf>,
) -> Result<PathBuf, Failure> {
    match codex_home.filter(|v| !v.is_empty()).map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => Ok(dir),
        Some(dir) => Ok(cwd.map_err(|e| Failure::File(e.kind()))?.join(dir)),
        None => home
            .filter(|h| h.is_absolute())
            .map(|h| h.join(".codex"))
            .ok_or(Failure::File(io::ErrorKind::NotFound)),
    }
}

/// `get` 은 인증 헤더로 요청을 한 번 보낸다. 설정 파일보다 로그인 파일을 먼저 읽어 설정이 깨져도 지문을 낸다.
fn fetch_with(
    dir: &Path,
    get: impl FnOnce(&[(&'static str, String)]) -> Result<Vec<u8>, UsageFail>,
) -> (Option<u64>, Result<CodexUsage, Failure>) {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let parsed = read(&dir.join("auth.json")).and_then(|file| match file {
        Some(file) => parse_login(&file).ok_or(Failure::Unreadable),
        None => Ok((None, Login::None)),
    });
    match parsed {
        Ok((account, login)) => (account, usage_with(dir, login, get)),
        Err(e) => (None, Err(e)),
    }
}

fn usage_with(
    dir: &Path,
    login: Login,
    get: impl FnOnce(&[(&'static str, String)]) -> Result<Vec<u8>, UsageFail>,
) -> Result<CodexUsage, Failure> {
    let default_server = read(&dir.join("config.toml"))?.is_none_or(|c| uses_default_server(&c));
    let body = match login {
        Login::ApiKey => return Ok(CodexUsage::NotSubscription),
        Login::Tokens(tokens) if default_server => get(&tokens.headers()).map_err(failure)?,
        _ => return Ok(CodexUsage::NeedsAppServer),
    };
    parse_usage(&body).ok_or(Failure::Unreadable)
}

/// 링크를 따라간 끝이 일반 파일일 때만 읽는다. 파일이 없으면 None.
fn read(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    let max = limits::get().usage_token_file_max_bytes;
    let bytes = || -> io::Result<Vec<u8>> {
        // 파이프는 여는 것만으로 멈추므로 열기 전에도 본다.
        regular(&fs::metadata(path)?)?;
        let file = File::open(path)?;
        regular(&file.metadata()?)?;
        let mut bytes = Vec::new();
        file.take(max as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    match bytes() {
        Ok(bytes) if bytes.len() > max => Err(Failure::TooLarge),
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Failure::File(e.kind())),
    }
}

fn regular(meta: &Metadata) -> io::Result<()> {
    if meta.is_file() {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// 맨 위 칸의 프로필·서버 주소만 본다. 해석하지 못하면 기본 서버로 보지 않는다.
fn uses_default_server(config: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Config {
        profile: Option<IgnoredAny>,
        chatgpt_base_url: Option<String>,
    }
    toml::from_slice::<Config>(config).is_ok_and(|c| {
        c.profile.is_none()
            && matches!(
                c.chatgpt_base_url.as_deref(),
                None | Some("https://chatgpt.com/backend-api" | "https://chatgpt.com/backend-api/")
            )
    })
}

enum Login {
    Tokens(Tokens),
    ApiKey,
    None,
}

/// 로그인 파일에서 필요한 칸만 읽는다. 해석하지 못하면 None. 계정 ID 를 읽었으면 그 지문도 낸다.
fn parse_login(file: &[u8]) -> Option<(Option<u64>, Login)> {
    #[derive(Deserialize)]
    struct AuthFile {
        tokens: Option<Pair>,
        /// 값은 읽지 않고 있는지만 본다.
        #[serde(rename = "OPENAI_API_KEY")]
        api_key: Option<IgnoredAny>,
    }
    #[derive(Deserialize)]
    struct Pair {
        access_token: Option<String>,
        account_id: Option<String>,
    }
    let auth: AuthFile = serde_json::from_slice(file).ok()?;
    let limits = limits::get();
    Some(match (auth.tokens, auth.api_key) {
        (Some(pair), _) => {
            let access = printable(pair.access_token, limits.usage_token_max_chars);
            let account = printable(pair.account_id, limits.usage_account_id_max_chars);
            let print = account.as_deref().map(fingerprint);
            match access.zip(account) {
                Some((access, account)) => (print, Login::Tokens(Tokens::new(access, account))),
                None => (print, Login::None),
            }
        }
        (None, Some(_)) => (None, Login::ApiKey),
        (None, None) => (None, Login::None),
    })
}

/// 계정이 바뀌었는지만 비교하는 값. 키 없는 고정 해시라 앱이 도는 동안 같은 계정은 같은 값이다.
fn fingerprint(account: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    account.hash(&mut hasher);
    hasher.finish()
}

/// 1~`max` 자의 인쇄 가능 ASCII 만 통과시킨다.
fn printable(value: Option<String>, max: usize) -> Option<String> {
    value.filter(|v| (1..=max).contains(&v.len()) && v.bytes().all(|b| (b' '..=b'~').contains(&b)))
}

/// 살아 있는 동안만 로그 가림 목록에 있다. 원문이 찍히지 않게 `Debug` 를 두지 않는다.
struct Tokens {
    access: String,
    account: String,
}

impl Tokens {
    fn new(access: String, account: String) -> Self {
        redact::register_secret(&access);
        redact::register_secret(&account);
        Self { access, account }
    }

    fn headers(&self) -> [(&'static str, String); 2] {
        [
            ("Authorization", format!("Bearer {}", self.access)),
            ("ChatGPT-Account-Id", self.account.clone()),
        ]
    }
}

impl Drop for Tokens {
    fn drop(&mut self) {
        redact::unregister_secret(&self.access);
        redact::unregister_secret(&self.account);
    }
}

/// 쓸 수 있는 창이 없으면 None. 두 창이 같은 종류면 앞의 것만.
pub(super) fn parse_usage(body: &[u8]) -> Option<CodexUsage> {
    let reply: Value = serde_json::from_slice(body).ok()?;
    let limit = &reply["rate_limit"];
    let mut windows: Vec<UsageWindow> = [
        window(&limit["primary_window"], WindowKind::FiveHour),
        window(&limit["secondary_window"], WindowKind::Weekly),
    ]
    .into_iter()
    .flatten()
    .collect();
    windows.dedup_by(|later, first| later.kind == first.kind);
    (!windows.is_empty()).then(|| CodexUsage::Read {
        windows,
        plan: reply["plan_type"].as_str().and_then(model_name),
    })
}

/// 길이로 종류를 정하고, 모르는 길이면 자리로 정한 `fallback`.
fn window(value: &Value, fallback: WindowKind) -> Option<UsageWindow> {
    Some(UsageWindow {
        kind: match value["limit_window_seconds"].as_u64() {
            Some(18_000) => WindowKind::FiveHour,
            Some(604_800) => WindowKind::Weekly,
            _ => fallback,
        },
        used_percent: percent(&value["used_percent"])?,
        resets_at: value["reset_at"]
            .as_i64()
            .and_then(|secs| DateTime::from_timestamp(secs, 0)),
    })
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
