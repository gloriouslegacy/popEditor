// jobs select: 연결 결정·다른 제공자 재시도 대상(spec F5·F6·F12 D3·D4, 순수).
// 판정은 호출자가 작업마다 한 번 만든 `ai::Board`(연결 8종 상태)만 본다.
use super::NoProvider;
use crate::ai::conn::{short_name, Transport, CONNS};
use crate::ai::keys::KeyState;
use crate::ai::{Badge, Board, SubState};
use crate::error::{text, AppError, ErrorCode};

/// 요청의 제공자 값 중 자동(F12 자동 선택).
pub(crate) const AUTO: &str = "auto";

/// 연결을 정하지 못한 이유. 명령 경계에서 `app_error` 로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// 자동인데 쓸 수 있는 구독이 없거나, 연결 표에 없는 id.
    NoProvider(NoProvider),
    /// 직접 고른 연결이 사용 불가(spec F5 E_PROVIDER_UNUSABLE). `status` 는 상태 글자 문구 키.
    Unusable {
        id: &'static str,
        status: &'static str,
    },
}

impl Refused {
    /// 화면 오류. 사용 불가 이유는 연결 카드와 같은 상태 글자(F12 auth 제거 과도기 결정).
    pub(crate) fn app_error(self) -> AppError {
        let Self::Unusable { id, status } = self else {
            return AppError::new(ErrorCode::NoProvider, &[]);
        };
        let params = [("provider", short_name(id)), ("status", text(status))];
        AppError::new(ErrorCode::ProviderUnusable, &params)
    }
}

/// P8 전 과도기: `ai::run` 에 HTTP 실행이 없어 CLI 연결만 실행 대상이다(P8 이 HTTP 실행을 붙이면 지움).
fn runs(id: &str) -> bool {
    CONNS
        .iter()
        .any(|c| c.id == id && c.transport == Transport::Cli)
}

/// 구독 상태 9종 → 카드 상태 글자 키(화면 F5 와 같은 키).
fn sub_key(state: SubState) -> &'static str {
    match state {
        SubState::Checking => "L_SUB_CHECKING",
        SubState::NotInstalled => "L_SUB_NOT_INSTALLED",
        SubState::LoginNeeded => "L_SUB_LOGIN_NEEDED",
        SubState::LoggingIn => "L_SUB_LOGGING_IN",
        SubState::Connected => "L_SUB_CONNECTED",
        SubState::NotSubscription => "L_SUB_NOT_SUBSCRIPTION",
        SubState::CheckFailed => "L_SUB_CHECK_FAILED",
        SubState::FreeBlocked => "L_SUB_FREE_BLOCKED",
        SubState::Disabled => "L_SUB_DISABLED",
    }
}

/// 판정 입력.
pub(crate) struct Providers<'a> {
    pub board: &'a Board,
}

impl Providers<'_> {
    /// 요청 `"auto"` → 자동 대상(구독만, T12.1), 지정 id → 그 연결만 본다(자동 전환 없음).
    /// 구독은 직접 선택 가능 상태, 키·무료 연결은 키를 읽을 수 있을 때만 통과.
    pub(crate) fn resolve(&self, requested: &str) -> Result<&'static str, Refused> {
        if requested == AUTO {
            return self.runnable().auto.ok_or(Refused::NoProvider(NoProvider));
        }
        let sub = self.board.subs.iter().find(|e| e.0 == requested);
        let key = self.board.keys.iter().find(|e| e.0 == requested);
        let (id, status) = match (sub, key) {
            (Some(&(id, _)), _) | (None, Some(&(id, _))) if !runs(id) => {
                (id, "L_AI_STATUS_NOT_SUPPORTED_YET")
            }
            (Some(&(id, s)), _) if s.direct() => return Ok(id),
            (Some(&(id, s)), _) => (id, sub_key(s)),
            (_, Some(&(id, KeyState::Readable))) => return Ok(id),
            (_, Some(&(id, KeyState::Missing))) => (id, "L_AI_STATUS_KEY_MISSING"),
            (_, Some(&(id, KeyState::Locked))) => (id, "L_AI_STATUS_KEY_LOCKED"),
            (None, None) => return Err(Refused::NoProvider(NoProvider)),
        };
        Err(Refused::Unusable { id, status })
    }

    /// "다른 제공자로 재시도" 대상(D3). None 이면 버튼을 숨긴다.
    pub(crate) fn retry_other(&self, current: &str) -> Option<&'static str> {
        self.runnable().retry_target(current)
    }

    /// 실행할 수 있는 연결만 남긴 Board. 자동 대상은 같은 규칙(board 순서)으로 다시 정한다.
    fn runnable(&self) -> Board {
        let b = self.board;
        let mut out = Board {
            subs: b.subs.iter().copied().filter(|e| runs(e.0)).collect(),
            keys: b.keys.iter().copied().filter(|e| runs(e.0)).collect(),
            auto: None,
            locked: b.locked,
        };
        if let Badge::Provider(id) = out.badge().0 {
            out.auto = Some(id);
        }
        out
    }
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
