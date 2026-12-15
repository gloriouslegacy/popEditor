// error: AppError·오류 코드·문구 카탈로그 조회(baseline D3·D6). 크레이트 안 모듈은 import 하지 않는다.
// 화면으로 가는 원문(E_CLI detail 등)은 이 모듈이 redact 를 모르므로 호출하는 쪽이 redact 를 거쳐 params 로 넘긴다.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// 오류·안내 문구 단일 원천(키 = 코드, 자리표시 `{name}`). 두 파일의 키 집합은 같다(F14, npm test 가 검사).
const CATALOG_KO: &str = include_str!("../../shared/messages.ko.json");
const CATALOG_EN: &str = include_str!("../../shared/messages.en.json");

/// 값이 문구 키(`L_…`)일 수 있는 param 이름(F14, 화면 `ui/messages.ts` KEY_PARAMS 와 같음).
const KEY_PARAMS: [&str; 6] = ["provider", "status", "field", "example", "card", "detail"];

/// 원인 칸 상한(문자 수, baseline D6-1).
const CAUSE_MAX_CHARS: usize = 512;

/// 문구 언어(F14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    Ko,
    En,
}

impl Lang {
    /// OS·웹뷰 언어 태그: `ko` 로 시작하면 한국어, 그 밖(빈 값 포함)은 English(F14, 화면과 같은 규칙).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "치명 대화상자 언어 선택(F14)이 부름")
    )]
    pub(crate) fn from_tag(tag: &str) -> Self {
        if tag.starts_with("ko") {
            Lang::Ko
        } else {
            Lang::En
        }
    }

    /// 명령 인자 `ko`/`en`. 그 밖 → E_FORMAT(field `language`, F14 무결성).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "기본 글을 만드는 명령의 language 인자(F14)가 부름"
        )
    )]
    pub(crate) fn from_arg(arg: &str) -> Result<Self, AppError> {
        match arg {
            "ko" => Ok(Lang::Ko),
            "en" => Ok(Lang::En),
            _ => Err(AppError::new(
                ErrorCode::Format,
                &[("field", "language"), ("example", "ko")],
            )),
        }
    }
}

/// 종단 로그 레벨의 뜻(baseline D6-1): 입력 거부 → INFO, 사람 조치 → ERROR. WARN 은 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Severity {
    Rejected,
    Fault,
}

/// 코드·카탈로그 키·필요한 자리표시·기본 레벨을 한곳에 적는다(목록과 enum 이 어긋나지 않게).
macro_rules! error_codes {
    ($($variant:ident => $code:literal [$($param:literal),*] $sev:ident,)+) => {
        /// Rust 백엔드가 만드는 오류 코드. 새 코드는 카탈로그에 문구를 먼저 넣고 여기에 더한다.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum ErrorCode {
            $($variant,)+
        }

        impl ErrorCode {
            #[cfg(test)]
            const ALL: &'static [ErrorCode] = &[$(ErrorCode::$variant,)+];

            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $code,)+
                }
            }

            #[cfg(test)]
            fn params(self) -> &'static [&'static str] {
                match self {
                    $(ErrorCode::$variant => &[$($param),*],)+
                }
            }

            fn severity(self) -> Severity {
                match self {
                    $(ErrorCode::$variant => Severity::$sev,)+
                }
            }
        }
    };
}

error_codes! {
    DataDir => "E_DATA_DIR" ["path"] Fault,
    Save => "E_SAVE" ["path"] Fault,
    UpdateVerify => "E_UPDATE_VERIFY" [] Fault,
    UpdateDownload => "E_UPDATE_DOWNLOAD" [] Fault,
    FileType => "E_FILE_TYPE" ["file", "allowed"] Rejected,
    FileSize => "E_FILE_SIZE" ["file", "limit"] Rejected,
    FileBroken => "E_FILE_BROKEN" ["file"] Rejected,
    ImagePixels => "E_IMAGE_PIXELS" ["file", "limit"] Rejected,
    ClipboardRead => "E_CLIPBOARD_READ" [] Fault,
    ReadOnly => "E_READONLY" [] Rejected,
    Required => "E_REQUIRED" ["field"] Rejected,
    Range => "E_RANGE" ["field", "min", "max"] Rejected,
    TooMany => "E_TOO_MANY" ["field", "n"] Rejected,
    Format => "E_FORMAT" ["field", "example"] Rejected,
    DupName => "E_DUP_NAME" [] Rejected,
    Token => "E_TOKEN" ["token"] Rejected,
    Filename => "E_FILENAME" [] Rejected,
    Keystore => "E_KEYSTORE" [] Fault,
    KeyUnlock => "E_KEY_UNLOCK" [] Fault,
    Ipc => "E_IPC" ["cmd"] Fault,
    NoProvider => "E_NO_PROVIDER" [] Fault,
    ProviderUnusable => "E_PROVIDER_UNUSABLE" ["provider", "status"] Fault,
    CliMissing => "E_CLI_MISSING" ["provider"] Fault,
    Login => "E_LOGIN" ["provider"] Fault,
    Limit => "E_LIMIT" ["provider"] Fault,
    BadResponse => "E_BAD_RESPONSE" ["provider"] Fault,
    Timeout => "E_TIMEOUT" ["provider"] Fault,
    Key => "E_KEY" ["provider"] Fault,
    KeyRead => "E_KEY_READ" ["provider"] Fault,
    Cli => "E_CLI" ["provider", "detail"] Fault,
    Network => "E_NETWORK" [] Fault,
    AiBusy => "E_AI_BUSY" ["provider"] Fault,
    Cancelled => "E_CANCELLED" [] Rejected,
}

/// 명령이 화면으로 돌려주는 오류. 직렬화 = `{ code, message, params }`(baseline D6).
/// severity·cause 는 로그 전용이라 직렬화·Display·비교에 넣지 않는다(baseline D6-1).
#[derive(Debug, Clone, Eq)]
pub(crate) struct AppError {
    code: ErrorCode,
    params: BTreeMap<String, String>,
    severity: Severity,
    cause: Option<String>,
}

/// 원인은 진단값이라 정체성이 아니다: code+params 만 비교한다.
impl PartialEq for AppError {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code && self.params == other.params
    }
}

impl AppError {
    /// 로그용 원인을 싣는다(512자에서 문자 경계로 자름, 이미 있으면 덮어씀).
    pub(crate) fn with_cause(mut self, cause: impl std::fmt::Display) -> Self {
        let mut text = cause.to_string();
        if let Some((cut, _)) = text.char_indices().nth(CAUSE_MAX_CHARS) {
            text.truncate(cut);
        }
        self.cause = Some(text);
        self
    }

    pub(crate) fn cause(&self) -> Option<&str> {
        self.cause.as_deref()
    }

    /// 같은 코드가 사람 조치 뜻일 때 번역 지점이 붙인다(예: 자기 저장 파일 손상 E_FILE_BROKEN).
    pub(crate) fn fault(mut self) -> Self {
        self.severity = Severity::Fault;
        self
    }

    pub(crate) fn level(&self) -> log::Level {
        match self.severity {
            Severity::Rejected => log::Level::Info,
            Severity::Fault => log::Level::Error,
        }
    }

    /// 종단 로그 조각 `err="<CODE: 문구>" cause="<원인|->"`(값은 `{:?}` 로 따옴표·제어 문자 이스케이프).
    pub(crate) fn for_log(&self) -> impl std::fmt::Display {
        let cause = self.cause().unwrap_or("-");
        format!("err={:?} cause={cause:?}", self.to_string())
    }
}

impl AppError {
    pub(crate) fn new(code: ErrorCode, params: &[(&str, &str)]) -> Self {
        let params = params
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Self {
            code,
            params,
            severity: code.severity(),
            cause: None,
        }
    }

    /// 한국어 메시지(직렬화 `message` 칸·Display·로그).
    pub(crate) fn message(&self) -> String {
        self.message_in(Lang::Ko)
    }

    /// 그 언어 문구에 키 param 을 해석한 params 를 채운 메시지. 문구가 없으면 코드 문자열(테스트가 누락을 막는다).
    pub(crate) fn message_in(&self, lang: Lang) -> String {
        let template = text_in(lang, self.code.as_str());
        render(template, &resolve_params(lang, &self.params))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message())
    }
}

impl std::error::Error for AppError {}

impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("AppError", 3)?;
        s.serialize_field("code", self.code.as_str())?;
        s.serialize_field("message", &self.message())?;
        s.serialize_field("params", &self.params)?;
        s.end()
    }
}

fn catalog(lang: Lang) -> &'static HashMap<String, String> {
    static KO: OnceLock<HashMap<String, String>> = OnceLock::new();
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    let (cell, json) = match lang {
        Lang::Ko => (&KO, CATALOG_KO),
        Lang::En => (&EN, CATALOG_EN),
    };
    cell.get_or_init(|| {
        serde_json::from_str(json)
            .expect("shared/messages.*.json must be flat string maps (checked by tests)")
    })
}

/// 앞 카탈로그부터 찾는다(en 에 없는 키는 ko 로, F14).
fn find<'a>(maps: [&'a HashMap<String, String>; 2], key: &str) -> Option<&'a str> {
    maps.into_iter()
        .find_map(|m| m.get(key))
        .map(String::as_str)
}

fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    find([catalog(lang), catalog(Lang::Ko)], key)
}

/// 그 언어 카탈로그 문구 그대로(en 에 없으면 ko). 둘 다 없는 키면 키 문자열.
pub(crate) fn text_in(lang: Lang, key: &'static str) -> &'static str {
    lookup(lang, key).unwrap_or(key)
}

/// 한국어 카탈로그 문구 그대로(params 에 문구를 넣을 때도 쓴다). 없는 키면 키 문자열.
pub(crate) fn text(key: &'static str) -> &'static str {
    text_in(Lang::Ko, key)
}

/// KEY_PARAMS 값이 카탈로그의 `L_` 키면 그 언어 문구로 바꾸고, 그 문구 안의 `{x}` 는 원래 params 로
/// 한 번만 채운다(재귀 없음, 화면 resolveParams 와 같은 규칙). 그 밖의 값은 그대로.
fn resolve_params(lang: Lang, params: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = params.clone();
    for name in KEY_PARAMS {
        let hit = params.get(name).filter(|v| v.starts_with("L_"));
        if let Some(text) = hit.and_then(|v| lookup(lang, v)) {
            out.insert(name.to_owned(), render(text, params));
        }
    }
    out
}

/// `{name}` 을 params 값으로 한 번에 바꾼다. 값 안의 `{…}` 는 다시 바꾸지 않고, 없는 이름은 그대로 둔다.
fn render(template: &str, params: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let hit = after
            .find('}')
            .and_then(|close| params.get(&after[..close]).map(|v| (close, v)));
        match hit {
            Some((close, value)) => {
                out.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// E_IMAGE_PIXELS `limit` 값(사람이 읽는 한국어 수): 만 단위로 나눠떨어지고 1억 미만이면 `4천만`·`2천5백만`·`50만`,
/// 아니면 숫자 그대로.
pub(crate) fn pixels_text(n: u64) -> String {
    let man = n / 10_000;
    if !n.is_multiple_of(10_000) || man == 0 || man >= 10_000 {
        return n.to_string();
    }
    let part = |d: u64, unit: &str| match d {
        0 => String::new(),
        _ => format!("{d}{unit}"),
    };
    let cheon = part(man / 1000, "천");
    let baek = part(man / 100 % 10, "백");
    format!("{cheon}{baek}{}만", part(man % 100, ""))
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
