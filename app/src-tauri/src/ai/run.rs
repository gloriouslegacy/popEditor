// ai run: 생성 실행 한 번(s4-structure §3) — discover → 작업 폴더(스키마·첨부 복사본) → 인증별 env → exec(마감·취소)
// → 분류. 프롬프트는 stdin, argv 는 provider 의 run_args(앱이 만든 값만), 키 원문은 env_set 으로만(API 키 방식일 때만).
use super::exec::{self, ExecResult, ExecSpec};
use super::provider::{CliOutput, Provider};
use super::workdir::WorkDir;
use super::{discover, keys, AuthKind, RunErrorKind, RunRequest, PROVIDERS, SCHEMA_FILE};
use crate::error::{AppError, ErrorCode};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 시도마다 마감(spec F6 "180초", 첫 요청·재요청 따로).
pub(crate) const DEADLINE: Duration = Duration::from_secs(180);
/// stdout·stderr 각각 보관 상한(core `extract_json` 의 1MiB 상한과 같게).
const MAX_OUTPUT: usize = 1024 * 1024;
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

    fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Svg => "svg",
        }
    }
}

/// 작업 폴더로 복사할 원본(앱 임시 폴더의 파일)과 확장자.
pub(crate) struct Attachment {
    pub source: PathBuf,
    pub ext: ImageExt,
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
    /// API 키 방식이면 `keys::load` 로 키를 읽어 env 로만 넘긴다. 계정이면 키 env 없이 실행.
    pub auth: AuthKind,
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
    Keystore,
    Cli(RunErrorKind),
}

impl Cause {
    pub(crate) fn code(&self) -> ErrorCode {
        match self {
            Self::NoProvider => ErrorCode::NoProvider,
            Self::Missing => ErrorCode::CliMissing,
            Self::Timeout => ErrorCode::Timeout,
            Self::Cancelled => ErrorCode::Cancelled,
            Self::Keystore => ErrorCode::Keystore,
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
    /// 표시 이름(문구의 `{provider}`). `NoProvider` 면 빈 문자열.
    pub provider: &'static str,
    pub cause: Cause,
}

impl RunError {
    /// 화면 오류. params 는 messages.ko.json 자리표시와 같다(`provider`, E_CLI 는 `detail` 도).
    pub(crate) fn app_error(&self) -> AppError {
        let code = self.cause.code();
        let provider = ("provider", self.provider);
        match &self.cause {
            Cause::NoProvider | Cause::Cancelled | Cause::Keystore => AppError::new(code, &[]),
            Cause::Cli(RunErrorKind::Cli { detail }) => {
                let detail = detail.as_deref().unwrap_or(UNKNOWN_DETAIL);
                AppError::new(code, &[provider, ("detail", detail)])
            }
            _ => AppError::new(code, &[provider]),
        }
    }
}

type Locate<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;
type LoadKey<'a> = &'a dyn Fn(&str) -> Result<Option<String>, AppError>;

/// 성공이면 시안 JSON 문자열(정규화 전 payload).
pub(crate) fn run(input: &RunInput) -> Result<String, RunError> {
    run_with(input, &discover::locate, &keys::load)
}

fn run_with(input: &RunInput, locate: Locate, load_key: LoadKey) -> Result<String, RunError> {
    let start = Instant::now();
    let Some(p) = PROVIDERS.iter().find(|p| p.spec().id == input.provider) else {
        log::warn!(target: "ai", "run unknown provider provider={:?}", input.provider);
        return Err(RunError {
            provider: "",
            cause: Cause::NoProvider,
        });
    };
    let result = attempt(*p, input, locate, load_key);
    let class = result.as_ref().map_or_else(|c| c.code().as_str(), |_| "ok");
    let ms = start.elapsed().as_millis();
    log::info!(target: "ai", "run finished provider={} auth={:?} class={class} elapsed_ms={ms}", p.spec().id, input.auth);
    result.map_err(|cause| RunError {
        provider: p.spec().display_name,
        cause,
    })
}

fn attempt(
    p: &dyn Provider,
    input: &RunInput,
    locate: Locate,
    load_key: LoadKey,
) -> Result<String, Cause> {
    let spec = p.spec();
    let program = locate(spec.command).ok_or(Cause::Missing)?;
    let env_set = key_env(p, input.auth, load_key)?;
    let work = WorkDir::create().map_err(|e| io_failure("work dir create", spec.id, &e))?;
    let req = prepare(&work, input).map_err(|e| io_failure("work dir prepare", spec.id, &e))?;
    let exec_spec = ExecSpec {
        program,
        args: p.run_args(&req),
        stdin: Some(input.stdin.as_bytes().to_vec()),
        env_set,
        env_remove: Vec::new(),
        cwd: req.workdir,
        deadline: input.deadline,
        max_output: MAX_OUTPUT,
        cancel: Some(Arc::clone(&input.cancel)),
    };
    match exec::run(&exec_spec) {
        ExecResult::Cancelled => Err(Cause::Cancelled),
        ExecResult::NotFound => Err(Cause::Missing),
        ExecResult::Failed(e) => Err(io_failure("exec", spec.id, &e)),
        ExecResult::Ran(o) if o.timed_out => Err(Cause::Timeout),
        ExecResult::Ran(o) => payload(p, &o.out, input.auth),
    }
}

/// 계정 로그인이면 빈 목록(exec 가 알려진 키 env 를 모두 지운다). API 키 방식인데 키가 없으면 E_KEY.
fn key_env(
    p: &dyn Provider,
    auth: AuthKind,
    load_key: LoadKey,
) -> Result<Vec<(String, String)>, Cause> {
    let spec = p.spec();
    if auth == AuthKind::Account {
        return Ok(Vec::new());
    }
    // 저장소 실패는 keys::load 가 WARN 으로 남겼다.
    let stored = load_key(spec.id).map_err(|_| Cause::Keystore)?;
    match (spec.key_env, stored) {
        (Some(env), Some(key)) => Ok(vec![(env.to_owned(), key)]),
        _ => {
            log::warn!(target: "ai", "run api key auth without stored key provider={}", spec.id);
            Err(Cause::Cli(RunErrorKind::Key))
        }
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
fn payload(p: &dyn Provider, out: &CliOutput, auth: AuthKind) -> Result<String, Cause> {
    if out.code == Some(0) {
        match p.extract_payload(&out.stdout) {
            Ok(payload) => return Ok(payload),
            Err(why) => {
                log::debug!(target: "ai", "run payload extract failed provider={} reason={why}", p.spec().id);
            }
        }
    }
    Err(Cause::Cli(p.classify(out, auth)))
}

/// 작업 폴더·실행 실패는 원문 없는 E_CLI(`알 수 없는 오류`)로, 종류는 로그에만.
fn io_failure(step: &str, id: &str, e: &io::Error) -> Cause {
    log::warn!(target: "ai", "run {step} failed provider={id} os_code={:?} error_kind={:?}", e.raw_os_error(), e.kind());
    Cause::Cli(RunErrorKind::Cli { detail: None })
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
