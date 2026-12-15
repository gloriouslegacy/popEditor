// ai run 실패: 원인 분류(`Cause`)·`RunError`·화면 오류 params 조립. 경로는 `ai::run::…` 재수출로 쓴다.
use super::RunErrorKind;
use crate::error::{pixels_text, AppError, ErrorCode};

// shortcut: 문구 원천(messages.ko.json)에 키가 없어 여기 둔다, 카탈로그에 키가 생기면 그 문구로 바꾼다.
const UNKNOWN_DETAIL: &str = "알 수 없는 오류";

/// 실패 원인. `Cli` 는 제공자 `classify` 결과(BadEnvelope = 형식 오류, 재요청 판단은 jobs 몫).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cause {
    NoProvider,
    Missing,
    Timeout,
    Cancelled,
    /// API 키 방식인데 키를 읽을 수 없음(없음·잠김·저장소 실패).
    KeyRead,
    /// HTTP: 서버에 닿지 못함(DNS·연결·TLS·프록시·허용 밖 호스트).
    Network,
    /// HTTP: 5xx·529·과부하.
    Busy,
    /// HTTP 첨부 이미지가 연결 한도·첨부 상한을 넘음(`limit_mb` 는 10진 MB 내림).
    FileSize {
        file: String,
        limit_mb: usize,
    },
    /// HTTP 첨부 이미지 픽셀 수가 상한(`max_pixels`)을 넘음.
    ImagePixels {
        file: String,
        max_pixels: u64,
    },
    /// HTTP 첨부 이미지를 읽거나 풀 수 없음.
    FileBroken {
        file: String,
    },
    Cli(RunErrorKind),
}

impl Cause {
    pub(crate) fn code(&self) -> ErrorCode {
        match self {
            Self::NoProvider => ErrorCode::NoProvider,
            Self::Missing => ErrorCode::CliMissing,
            Self::Timeout => ErrorCode::Timeout,
            Self::Cancelled => ErrorCode::Cancelled,
            Self::KeyRead => ErrorCode::KeyRead,
            Self::Network => ErrorCode::Network,
            Self::Busy => ErrorCode::AiBusy,
            Self::FileSize { .. } => ErrorCode::FileSize,
            Self::ImagePixels { .. } => ErrorCode::ImagePixels,
            Self::FileBroken { .. } => ErrorCode::FileBroken,
            Self::Cli(RunErrorKind::Limit) => ErrorCode::Limit,
            Self::Cli(RunErrorKind::Login) => ErrorCode::Login,
            Self::Cli(RunErrorKind::Key) => ErrorCode::Key,
            Self::Cli(RunErrorKind::Cli { .. }) => ErrorCode::Cli,
            Self::Cli(RunErrorKind::BadEnvelope) => ErrorCode::BadResponse,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunError {
    /// 연결 짧은 이름(`L_CONN_*`, 문구의 `{provider}`). `NoProvider` 면 빈 문자열.
    pub provider: &'static str,
    pub cause: Cause,
    /// 로그 전용 원인(봉투 사유·io 단계·OS 코드·키 저장소 원인). 키·CLI 출력 원문·프롬프트는 넣지 않는다.
    pub why: Option<String>,
}

/// 실패 원인과 로그 전용 원인(`RunError::why`). 연결 이름은 `run_with` 가 붙인다.
pub(super) type Fail = (Cause, Option<String>);

impl RunError {
    /// 실패의 의미 레벨(D6-1): 사용자 취소만 INFO, 그 밖은 사람 조치 ERROR.
    #[cfg(test)]
    pub(crate) fn level(&self) -> log::Level {
        if self.cause == Cause::Cancelled {
            log::Level::Info
        } else {
            log::Level::Error
        }
    }

    /// 화면 오류. params 는 messages.ko.json 자리표시와 같다(`provider`, E_CLI 는 `detail` 도, 첨부 오류는 `file`·`limit` 만).
    pub(crate) fn app_error(&self) -> AppError {
        let code = self.cause.code();
        let provider = ("provider", self.provider);
        match &self.cause {
            Cause::NoProvider | Cause::Cancelled | Cause::Network => AppError::new(code, &[]),
            Cause::FileSize { file, limit_mb } => {
                AppError::new(code, &[("file", file), ("limit", &limit_mb.to_string())])
            }
            Cause::ImagePixels { file, max_pixels } => AppError::new(
                code,
                &[("file", file), ("limit", &pixels_text(*max_pixels))],
            ),
            Cause::FileBroken { file } => AppError::new(code, &[("file", file)]),
            Cause::Cli(RunErrorKind::Cli { detail }) => {
                let detail = detail.as_deref().unwrap_or(UNKNOWN_DETAIL);
                AppError::new(code, &[provider, ("detail", detail)])
            }
            _ => AppError::new(code, &[provider]),
        }
    }
}
