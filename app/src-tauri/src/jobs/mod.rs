// jobs: AI 작업 조율(spec F5·F6·F7). select 제공자·pick 템플릿 배정·prompt 요청 문서·generate 생성 흐름·
// edit 수정 흐름·edit_prompt 수정 요청 문서·attempts 재요청 루프·commands 명령·events 진행 이벤트, 진행 중 작업 자리 JobStore.
mod attempts;
mod commands;
mod commands_edit;
#[cfg(test)]
mod conn_e2e_tests;
mod edit;
mod edit_prompt;
mod events;
mod generate;
mod lifecycle;
mod pick;
mod prompt;
#[cfg(test)]
mod real_cli_bench;
#[cfg(test)]
mod real_cli_edit_bench;
mod select;
mod skill_block;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::{AppError, ErrorCode};
pub(crate) use commands::*; // jobs_generate·jobs_edit·jobs_cancel(+ tauri 명령 매크로)

type Current = Option<(String, Arc<AtomicBool>)>;

/// 진행 중 작업 자리(동시 1개, boot 가 manage): 작업 ID 와 취소 플래그. 락 안에서는 자리만 바꾼다.
/// 복제본은 같은 자리를 가리킨다(작업 스레드·패닉 감시가 자리를 비우려고 들고 간다).
#[derive(Clone)]
pub(crate) struct JobStore(Arc<Mutex<Current>>);

impl JobStore {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    fn lock(&self) -> MutexGuard<'_, Current> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 빈 자리면 `id` 를 올리고 취소 플래그를 준다. 작업이 이미 있으면 E_TOO_MANY(job 최대 1개).
    fn begin(&self, id: &str) -> Result<Arc<AtomicBool>, AppError> {
        let mut slot = self.lock();
        if slot.is_some() {
            let params = [("field", "job"), ("n", "1")];
            return Err(AppError::new(ErrorCode::TooMany, &params));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *slot = Some((id.to_owned(), Arc::clone(&cancel)));
        Ok(cancel)
    }

    fn end(&self, id: &str) {
        let mut slot = self.lock();
        if slot.as_ref().is_some_and(|(j, _)| j == id) {
            *slot = None;
        }
    }

    /// 지금 작업이 `id` 면 취소 플래그를 세운다(exec 폴링이 프로세스 트리를 끝냄). 없거나 다른 작업이면 false.
    fn cancel(&self, id: &str) -> bool {
        let slot = self.lock();
        let hit = slot.as_ref().filter(|(j, _)| j == id);
        if let Some((_, cancel)) = hit {
            cancel.store(true, Ordering::SeqCst);
        }
        hit.is_some()
    }
}

/// 생성 실패 원인(spec F6 표 9종, `ai::run::Cause` 와 KeyRead 까지 맞춤). 재시도 버튼 판단(select)에 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    CliMissing,
    Login,
    Limit,
    BadResponse,
    Timeout,
    Key,
    KeyRead,
    Network,
    AiBusy,
    FileSize,
    ImagePixels,
    FileBroken,
    Cli,
    Cancelled,
}

impl Cause {
    /// `ai::run` 실행 실패 원인 → 생성 실패 원인. `NoProvider` 는 실행 전 판정 몫이라 None.
    fn from_run(cause: &crate::ai::run::Cause) -> Option<Self> {
        use crate::ai::{run::Cause as C, RunErrorKind as K};
        Some(match cause {
            C::NoProvider => return None,
            C::Missing => Self::CliMissing,
            C::Timeout => Self::Timeout,
            C::Cancelled => Self::Cancelled,
            C::KeyRead => Self::KeyRead,
            C::Network => Self::Network,
            C::Busy => Self::AiBusy,
            C::FileSize { .. } => Self::FileSize,
            C::ImagePixels { .. } => Self::ImagePixels,
            C::FileBroken { .. } => Self::FileBroken,
            C::Cli(K::Limit) => Self::Limit,
            C::Cli(K::Login) => Self::Login,
            C::Cli(K::Key) => Self::Key,
            C::Cli(K::Cli { .. }) => Self::Cli,
            // generate 는 봉투 오류를 재요청 대상으로 먼저 가로채 여기 오지 않는다. 짝을 맞춰 둔다.
            C::Cli(K::BadEnvelope) => Self::BadResponse,
        })
    }
}

/// 사용할 수 있는 제공자가 없다(spec F5 E_NO_PROVIDER). 명령 경계에서 AppError 로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NoProvider;
