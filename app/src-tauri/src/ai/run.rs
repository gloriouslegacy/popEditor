// ai run: 생성 실행 한 번(s4-structure §3) — discover → 작업 폴더(스키마·첨부 복사본) → exec(마감·취소, 키 env 없음)
// → 분류. 프롬프트는 stdin, argv 는 provider 의 run_args(앱이 만든 값만). HTTP 연결은 `http::run` 으로(방언 확인 뒤 키 읽기).
use super::conn::{short_name, Conn, Transport, CONNS};
use super::exec::{self, ExecResult, ExecSpec};
use super::http::run::{self as http_run, Route};
use super::model::{self, ModelChoice};
use super::provider::{CliOutput, Provider};
use super::workdir::WorkDir;
use super::{discover, keys, RunErrorKind, RunRequest, PROVIDERS, SCHEMA_FILE};
use crate::error::{pixels_text, AppError, ErrorCode};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 시도마다 마감(spec F6 "180초", 첫 요청·재요청 따로).
pub(crate) const DEADLINE: Duration = Duration::from_secs(180);
/// stdout·stderr 각각, HTTP 는 모은 글의 보관 상한(core `extract_json` 의 1MiB 상한과 같게).
pub(super) const MAX_OUTPUT: usize = 1024 * 1024;
// shortcut: 문구 원천(messages.ko.json)에 키가 없어 여기 둔다, 카탈로그에 키가 생기면 그 문구로 바꾼다.
const UNKNOWN_DETAIL: &str = "알 수 없는 오류";

/// 첨부 확장자 허용 목록. 작업 폴더 복사본 이름 `a<n>.<ext>` 의 `<ext>` 가 된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageExt {
    Png,
    Jpg,
    Svg,
}

impl ImageExt {
    /// 대소문자 무시, `jpeg` 는 `jpg`. 목록 밖(`-` 로 시작하는 값 포함)은 None.
    pub(crate) fn parse(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpg),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Svg => "svg",
        }
    }

    /// HTTP 요청 본문에 그림으로 싣는가(SVG 는 글 설명만). http 본문과 jobs 프롬프트 문구의 단일 판정.
    pub(crate) fn inline(self) -> bool {
        self != Self::Svg
    }
}

/// 작업 폴더로 복사할 원본(앱 임시 폴더의 파일)과 확장자.
pub(crate) struct Attachment {
    pub source: PathBuf,
    pub ext: ImageExt,
    /// 사용자가 고른 원래 파일 이름(경로 없음). HTTP 첨부 오류 문구의 `{file}` 에만 쓴다.
    pub name: String,
}

/// 실행 한 번의 입력. Debug 를 derive 하지 않는다: `stdin` 에 사용자 프롬프트가 들어 있다.
pub(crate) struct RunInput {
    /// 기능 표 id(`claude`·`codex`·`agy`).
    pub provider: String,
    /// 프롬프트 문서 전체(stdin).
    pub stdin: String,
    /// 와이어 JSON Schema 문자열. 작업 폴더 `SCHEMA_FILE` 에도 쓴다(codex `--output-schema`).
    pub schema: String,
    pub attachments: Vec<Attachment>,
    /// 모델·추론 강도(`model::validate`·`normalize` 결과). 인자는 run_args 앞에 붙는다.
    pub choice: ModelChoice,
    /// 보통 `DEADLINE`.
    pub deadline: Duration,
    pub cancel: Arc<AtomicBool>,
}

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

type Locate<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

/// HTTP 연결의 키 읽기(`keys::load` 꼴)와 주소·시간. 테스트는 가짜 키·가짜 서버로 바꾼다.
pub(super) struct Http<'a> {
    pub key: fn(&str) -> Result<Option<String>, AppError>,
    pub route: Route<'a>,
}

const PROD_HTTP: Http<'static> = Http {
    key: keys::load,
    route: Route::PROD,
};

/// 성공이면 시안 JSON 문자열(정규화 전 payload).
pub(crate) fn run(input: &RunInput) -> Result<String, RunError> {
    run_with(input, &discover::locate, &PROD_HTTP)
}

/// 모든 경로(모르는 제공자 포함)가 `run finished` 한 줄로 끝난다. 실패의 종단은 jobs 줄이라 실패는 DEBUG 추적(D6-1).
pub(super) fn run_with(input: &RunInput, locate: Locate, http: &Http) -> Result<String, RunError> {
    let start = Instant::now();
    let conn = CONNS.iter().find(|c| c.id == input.provider);
    let result = match conn {
        Some(c) => dispatch(c, input, locate, http).map_err(|(cause, why)| RunError {
            provider: short_name(c.id),
            cause,
            why,
        }),
        None => Err(RunError {
            provider: "",
            cause: Cause::NoProvider,
            why: None,
        }),
    };
    let (level, class, why) = match &result {
        Ok(_) => (log::Level::Info, "ok", None),
        Err(e) => (log::Level::Debug, e.cause.code().as_str(), e.why.as_deref()),
    };
    let id = conn.map_or(input.provider.as_str(), |c| c.id);
    let ms = start.elapsed().as_millis();
    log::log!(target: "ai", level, "run finished provider={id:?} class={class} why={:?} elapsed_ms={ms}", why.unwrap_or("-"));
    result
}

/// 실행기가 있는 연결(jobs 선택의 단일 원천): CLI 는 기능 표에 제공자가 있고, HTTP 는 방언이 붙은 연결(`http::run`).
pub(crate) fn runnable(id: &str) -> bool {
    CONNS.iter().any(|c| {
        c.id == id
            && match c.transport {
                Transport::Cli => PROVIDERS.iter().any(|p| p.spec().id == id),
                Transport::Http => http_run::supported(id),
            }
    })
}

/// HTTP 연결은 HTTP 실행으로(방언 확인 뒤 키 읽기), CLI 연결은 기능 표의 제공자로.
fn dispatch(
    c: &'static Conn,
    input: &RunInput,
    locate: Locate,
    http: &Http,
) -> Result<String, Fail> {
    if c.transport == Transport::Http {
        return http_run::run(c, input, http.key, &http.route);
    }
    match PROVIDERS.iter().find(|p| p.spec().id == c.id) {
        Some(p) => attempt(*p, input, locate),
        None => Err((Cause::NoProvider, None)),
    }
}

/// CLI 를 실행하는 중인 생성·수정 수(HTTP 연결은 세지 않는다).
static CLI_RUNS: AtomicUsize = AtomicUsize::new(0);

/// CLI 로 시안을 만들거나 고치는 중인가.
pub(crate) fn cli_busy() -> bool {
    CLI_RUNS.load(Ordering::Relaxed) > 0
}

/// 실행 하나를 센다. 패닉해도 되돌린다.
struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn attempt(p: &dyn Provider, input: &RunInput, locate: Locate) -> Result<String, Fail> {
    let spec = p.spec();
    let program = locate(spec.command).ok_or((Cause::Missing, None))?;
    let work = WorkDir::create().map_err(|e| io_failure("work dir create", &e))?;
    let req = prepare(&work, input).map_err(|e| io_failure("work dir prepare", &e))?;
    // 모델·강도는 앞에: claude `--add-dir` 는 가변 인자라 맨 끝이어야 한다.
    let mut args = model::args(spec.id, &input.choice);
    args.extend(p.run_args(&req));
    let exec_spec = ExecSpec {
        program,
        args,
        stdin: Some(input.stdin.as_bytes().to_vec()),
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: req.workdir,
        deadline: input.deadline,
        max_output: MAX_OUTPUT,
        cancel: Some(Arc::clone(&input.cancel)),
    };
    let _running = Counted::new(&CLI_RUNS);
    match exec::run(&exec_spec) {
        ExecResult::Cancelled => Err((Cause::Cancelled, None)),
        ExecResult::NotFound => Err((Cause::Missing, None)),
        ExecResult::Failed(e) => Err(io_failure("exec", &e)),
        ExecResult::Ran(o) if o.timed_out => Err((Cause::Timeout, None)),
        ExecResult::Ran(o) => payload(p, &o.out),
    }
}

/// 작업 폴더에 스키마 파일과 첨부 복사본 `a1.<ext>`… 을 쓴다(원래 파일 이름은 stdin 문서에만).
fn prepare(work: &WorkDir, input: &RunInput) -> io::Result<RunRequest> {
    let dir = work.path();
    std::fs::write(dir.join(SCHEMA_FILE), &input.schema)?;
    let attachments = input
        .attachments
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let to = dir.join(format!("a{}.{}", i + 1, a.ext.as_str()));
            std::fs::copy(&a.source, &to).map(|_| to)
        })
        .collect::<io::Result<_>>()?;
    Ok(RunRequest {
        workdir: dir.to_path_buf(),
        schema: input.schema.clone(),
        attachments,
    })
}

/// 종료 0 이고 봉투가 정상이면 payload, 아니면 제공자 문구 분류(s4-structure §3 판정 4~8).
/// 봉투 해제 실패 사유(고정 문구, CLI 출력 원문 아님)는 why 로.
fn payload(p: &dyn Provider, out: &CliOutput) -> Result<String, Fail> {
    let mut why = None;
    if out.code == Some(0) {
        match p.extract_payload(&out.stdout) {
            Ok(payload) => return Ok(payload),
            Err(reason) => why = Some(reason.to_owned()),
        }
    }
    Err((Cause::Cli(p.classify(out)), why))
}

/// 작업 폴더·실행 실패는 원문 없는 E_CLI(`알 수 없는 오류`)로, 단계·OS 코드·종류는 why 로(로그에만).
fn io_failure(step: &str, e: &io::Error) -> Fail {
    let why = format!(
        "{step} os_code={:?} error_kind={:?}",
        e.raw_os_error(),
        e.kind()
    );
    (Cause::Cli(RunErrorKind::Cli { detail: None }), Some(why))
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
