// jobs: AI 작업 조율(spec F5·F6). 지금은 순수 함수(select 제공자·pick 템플릿 배정·prompt 요청 문서)만 있다.
// 명령 jobs_generate·jobs_cancel·JobStore 가 붙기 전이라 앱 빌드에서는 아직 쓰는 곳이 없다.
#![cfg_attr(not(test), expect(dead_code))]

mod pick;
mod prompt;
mod select;

/// 생성 실패 원인(spec F6 표 8종).
/// shortcut: error::ErrorCode 에 E_LOGIN·E_LIMIT 등이 아직 없어 jobs 안에 둔다, H8 이 코드를 넣으면 그쪽으로 옮긴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    CliMissing,
    Login,
    Limit,
    BadResponse,
    Timeout,
    Key,
    Cli,
    Cancelled,
}

/// 사용할 수 있는 제공자가 없다(spec F5 E_NO_PROVIDER). 명령 경계에서 AppError 로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NoProvider;
