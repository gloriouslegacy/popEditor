// jobs: AI 작업 조율(spec F5·F6). select 제공자·pick 템플릿 배정·prompt 요청 문서·generate 생성 흐름.
// 명령 jobs_generate·jobs_cancel·JobStore 가 붙기 전이라 앱 빌드에서는 아직 쓰는 곳이 없다.
#![cfg_attr(not(test), expect(dead_code))]

mod generate;
mod pick;
mod prompt;
mod select;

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
