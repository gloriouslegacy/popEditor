// error: AppError·오류 코드·문구 카탈로그 조회(baseline D3·D6). 크레이트 안 모듈은 import 하지 않는다.
// 화면으로 가는 원문(E_CLI detail 등)은 이 모듈이 redact 를 모르므로 호출하는 쪽이 redact 를 거쳐 params 로 넘긴다.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// 오류·안내 문구 단일 원천(키 = 코드, 자리표시 `{name}`).
const CATALOG_JSON: &str = include_str!("../../shared/messages.ko.json");

/// 원인 칸 상한(문자 수, baseline D6-1).
const CAUSE_MAX_CHARS: usize = 512;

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

    /// 카탈로그 문구에 params 를 채운 화면 메시지. 문구가 없으면 코드 문자열(테스트가 누락을 막는다).
    pub(crate) fn message(&self) -> String {
        render(text(self.code.as_str()), &self.params)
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

fn catalog() -> &'static HashMap<String, String> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON)
            .expect("shared/messages.ko.json must be a flat string map (checked by tests)")
    })
}

/// 카탈로그 문구 그대로(params 에 문구를 넣을 때도 쓴다). 없는 키면 키 문자열.
pub(crate) fn text(key: &'static str) -> &'static str {
    catalog().get(key).map_or(key, String::as_str)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn placeholders(template: &str) -> BTreeSet<&str> {
        template
            .split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|(name, _)| name))
            .collect()
    }

    #[test]
    fn catalog_is_flat_map_with_wellformed_texts() {
        let catalog = catalog();
        assert!(!catalog.is_empty());
        for (key, text) in catalog {
            assert!(!text.trim().is_empty(), "{key}: empty text");
            assert!(!text.contains(['<', '>']), "{key}: <…> -> {{name}}");
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            for name in placeholders(text) {
                let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase());
                assert!(ok, "{key}: bad placeholder {{{name}}}");
            }
        }
    }

    #[test]
    fn every_rust_code_has_catalog_text() {
        let missing: Vec<&str> = ErrorCode::ALL
            .iter()
            .map(|c| c.as_str())
            .filter(|c| !catalog().contains_key(*c))
            .collect();
        assert!(missing.is_empty(), "not in messages.ko.json: {missing:?}");
    }

    #[test]
    fn declared_params_match_catalog_placeholders() {
        for code in ErrorCode::ALL {
            let declared: BTreeSet<&str> = code.params().iter().copied().collect();
            let text = &catalog()[code.as_str()];
            assert_eq!(declared, placeholders(text), "{}", code.as_str());
        }
    }

    #[test]
    fn message_fills_every_placeholder() {
        for code in ErrorCode::ALL {
            let params: Vec<(&str, &str)> = code.params().iter().map(|p| (*p, "값")).collect();
            let message = AppError::new(*code, &params).message();
            assert!(!message.contains(['{', '}']), "{code:?}: {message}");
        }
    }

    #[test]
    fn data_dir_message_and_wire_shape() {
        let err = AppError::new(ErrorCode::DataDir, &[("path", r"C:\data")]);
        assert_eq!(err.message(), r"C:\data를 만들 수 없습니다");
        assert_eq!(err.to_string(), r"E_DATA_DIR: C:\data를 만들 수 없습니다");
        let wire = serde_json::to_value(&err).expect("AppError serializes");
        let expected = serde_json::json!({
            "code": "E_DATA_DIR",
            "message": r"C:\data를 만들 수 없습니다",
            "params": { "path": r"C:\data" },
        });
        assert_eq!(wire, expected);
    }

    #[test]
    fn render_is_single_pass_and_keeps_unknown_names() {
        let params = BTreeMap::from([
            ("a".to_owned(), "{b}".to_owned()),
            ("b".to_owned(), "x".to_owned()),
        ]);
        assert_eq!(render("{a}-{b}-{c}-{", &params), "{b}-x-{c}-{");
    }

    #[test]
    fn cause_is_not_serialized_or_displayed() {
        let plain = AppError::new(ErrorCode::DataDir, &[("path", r"C:\data")]);
        let caused = plain.clone().with_cause("kind=PermissionDenied os=5");
        assert_eq!(caused.cause(), Some("kind=PermissionDenied os=5"));
        let wire = serde_json::to_value(&caused).expect("AppError serializes");
        assert_eq!(wire, serde_json::to_value(&plain).expect("serializes"));
        assert_eq!(wire.as_object().map(|o| o.len()), Some(3));
        assert_eq!(caused.to_string(), plain.to_string());
    }

    #[test]
    fn default_level_follows_code_table() {
        use ErrorCode::*;
        let rejected = [
            FileType, FileSize, FileBroken, ReadOnly, Required, Range, TooMany, Format, DupName,
            Token, Filename, Cancelled,
        ];
        for code in ErrorCode::ALL {
            let want = if rejected.contains(code) {
                log::Level::Info
            } else {
                log::Level::Error
            };
            assert_eq!(AppError::new(*code, &[]).level(), want, "{code:?}");
        }
    }

    #[test]
    fn fault_raises_rejected_code_to_error() {
        let err = AppError::new(ErrorCode::FileBroken, &[("file", "a.json")]);
        assert_eq!(err.level(), log::Level::Info);
        assert_eq!(err.fault().level(), log::Level::Error);
    }

    #[test]
    fn with_cause_cuts_at_512_chars_and_overwrites() {
        let long = "가".repeat(CAUSE_MAX_CHARS + 88);
        let err = AppError::new(ErrorCode::Save, &[("path", "p")]).with_cause(&long);
        let cause = err.cause().expect("cause set");
        assert_eq!(cause.chars().count(), CAUSE_MAX_CHARS);
        assert!(long.starts_with(cause));
        assert_eq!(err.with_cause("short").cause(), Some("short"));
    }

    #[test]
    fn eq_ignores_cause_and_for_log_shows_it() {
        let a = AppError::new(ErrorCode::Ipc, &[("cmd", "x")]);
        let b = a.clone().with_cause("io");
        assert_eq!(a, b);
        assert_ne!(a, AppError::new(ErrorCode::Ipc, &[("cmd", "y")]));
        let shown = format!("err={:?} cause=\"io\"", a.to_string());
        assert_eq!(b.for_log().to_string(), shown);
        assert!(a.for_log().to_string().ends_with(r#"cause="-""#));
    }
}
