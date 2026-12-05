// error: AppError·오류 코드·문구 카탈로그 조회(baseline D3·D6). 크레이트 안 모듈은 import 하지 않는다.
// 화면으로 가는 원문(E_CLI detail 등)은 이 모듈이 redact 를 모르므로 호출하는 쪽이 redact 를 거쳐 params 로 넘긴다.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// 오류·안내 문구 단일 원천(키 = 코드, 자리표시 `{name}`).
const CATALOG_JSON: &str = include_str!("../../shared/messages.ko.json");

/// 코드·카탈로그 키·필요한 자리표시를 한곳에 적는다(목록과 enum 이 어긋나지 않게).
macro_rules! error_codes {
    ($($variant:ident => $code:literal [$($param:literal),*],)+) => {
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
        }
    };
}

error_codes! {
    DataDir => "E_DATA_DIR" ["path"],
    Save => "E_SAVE" ["path"],
    UpdateVerify => "E_UPDATE_VERIFY" [],
    UpdateDownload => "E_UPDATE_DOWNLOAD" [],
    FileType => "E_FILE_TYPE" ["file", "allowed"],
    FileSize => "E_FILE_SIZE" ["file", "limit"],
    FileBroken => "E_FILE_BROKEN" ["file"],
    ReadOnly => "E_READONLY" [],
    Required => "E_REQUIRED" ["field"],
    Range => "E_RANGE" ["field", "min", "max"],
    TooMany => "E_TOO_MANY" ["field", "n"],
    Format => "E_FORMAT" ["field", "example"],
    DupName => "E_DUP_NAME" [],
    Token => "E_TOKEN" ["token"],
    Filename => "E_FILENAME" [],
    Keystore => "E_KEYSTORE" [],
    Ipc => "E_IPC" ["cmd"],
    NoProvider => "E_NO_PROVIDER" [],
    CliMissing => "E_CLI_MISSING" ["provider"],
    Login => "E_LOGIN" ["provider"],
    Limit => "E_LIMIT" ["provider"],
    BadResponse => "E_BAD_RESPONSE" ["provider"],
    Timeout => "E_TIMEOUT" ["provider"],
    Key => "E_KEY" ["provider"],
    Cli => "E_CLI" ["provider", "detail"],
    Cancelled => "E_CANCELLED" [],
}

/// 명령이 화면으로 돌려주는 오류. 직렬화 = `{ code, message, params }`(baseline D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppError {
    code: ErrorCode,
    params: BTreeMap<String, String>,
}

impl AppError {
    pub(crate) fn new(code: ErrorCode, params: &[(&str, &str)]) -> Self {
        let params = params
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Self { code, params }
    }

    /// 카탈로그 문구에 params 를 채운 화면 메시지. 문구가 없으면 코드 문자열(테스트가 누락을 막는다).
    pub(crate) fn message(&self) -> String {
        let code = self.code.as_str();
        catalog()
            .get(code)
            .map_or_else(|| code.to_owned(), |t| render(t, &self.params))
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
}
