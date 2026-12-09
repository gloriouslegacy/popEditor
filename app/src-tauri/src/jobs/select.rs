// jobs select: 제공자 결정·다른 제공자 재시도 대상·API 키 재시도 표시 조건(spec F5·F6, 순수).
// 설정 값은 호출자가 ai::overview 와 같은 모양(우선순위·인증 방식·키 상태)으로 바꿔 넘긴다. 상태 행은 캐시 값.
use std::collections::BTreeMap;

use super::{Cause, NoProvider};
use crate::ai::{self, keys::KeyState, AuthKind, StatusRow, Unusable};
use crate::error::{text, AppError, ErrorCode};

/// 요청의 제공자 값 중 자동(F2 기본 제공자).
pub(crate) const AUTO: &str = "auto";

/// 제공자를 정하지 못한 이유. 명령 경계에서 `app_error` 로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// 자동인데 사용 가능한 제공자가 없거나, 상태 행에 없는 id.
    NoProvider(NoProvider),
    /// 직접 고른 제공자가 사용 불가(spec F5 E_PROVIDER_UNUSABLE).
    Unusable { id: &'static str, why: Unusable },
}

impl Refused {
    /// 화면 오류. 사용 불가 이유는 설정 창과 같은 상태 글자(카탈로그 `L_AI_STATUS_*`)로 넣는다.
    pub(crate) fn app_error(self) -> AppError {
        let Self::Unusable { id, why } = self else {
            return AppError::new(ErrorCode::NoProvider, &[]);
        };
        let spec = ai::PROVIDERS.iter().map(|p| p.spec()).find(|s| s.id == id);
        let params = [
            ("provider", spec.map_or(id, |s| s.display_name)),
            ("status", text(status_key(why))),
        ];
        AppError::new(ErrorCode::ProviderUnusable, &params)
    }
}

/// 화면 `ConnBadge.tsx` 의 이유 → 문구 키 표와 같다.
fn status_key(why: Unusable) -> &'static str {
    match why {
        Unusable::NotInstalled => "L_AI_STATUS_NOT_INSTALLED",
        Unusable::KeyMissing => "L_AI_STATUS_KEY_MISSING",
        Unusable::KeyLocked => "L_AI_STATUS_KEY_LOCKED",
        Unusable::CheckFailed => "L_AI_STATUS_CHECK_FAILED",
        Unusable::Expired => "L_AI_STATUS_EXPIRED",
        Unusable::LoggedOut => "L_AI_STATUS_LOGGED_OUT",
        Unusable::FreePlan => "L_AI_STATUS_FREE_PLAN",
    }
}

/// 판정 입력. `auth`·`keys` 에 없는 id 는 계정 로그인·키 없음.
pub(crate) struct Providers<'a> {
    pub rows: &'a [StatusRow],
    pub order: &'a [String],
    pub auth: &'a BTreeMap<String, AuthKind>,
    pub keys: &'a BTreeMap<String, KeyState>,
}

impl Providers<'_> {
    /// 요청 `"auto"` → 우선순위상 첫 사용 가능(F2 기본 제공자와 같은 판정), 지정 id → 그 행만 본다(자동 전환 없음).
    /// `auth_override` 가 있으면 이 요청만 그 인증 방식으로 본다("API 키로 재시도").
    pub(crate) fn resolve(
        &self,
        requested: &str,
        auth_override: Option<AuthKind>,
    ) -> Result<&'static str, Refused> {
        if requested != AUTO {
            return self.check(requested, auth_override);
        }
        let mut order = self.order.iter();
        order
            .find_map(|id| self.check(id, auth_override).ok())
            .ok_or(Refused::NoProvider(NoProvider))
    }

    /// "다른 제공자로 재시도" 대상 = 현재를 뺀 우선순위상 첫 사용 가능. None 이면 버튼을 숨긴다.
    pub(crate) fn retry_other(&self, current: &str) -> Option<&'static str> {
        self.order
            .iter()
            .filter(|id| *id != current)
            .find_map(|id| self.check(id, None).ok())
    }

    /// "API 키로 재시도" 표시 = 원인 E_LOGIN·E_LIMIT ∧ 현재 인증 방식 계정 로그인 ∧ 그 제공자의 키를 읽을 수 있음.
    pub(crate) fn retry_key(&self, current: &str, cause: Cause) -> bool {
        matches!(cause, Cause::Login | Cause::Limit)
            && self.auth.get(current) != Some(&AuthKind::ApiKey)
            && self.keys.get(current) == Some(&KeyState::Readable)
    }

    /// 사용 가능한 행이면 그 id(overview 와 같은 판정).
    fn check(&self, id: &str, auth_override: Option<AuthKind>) -> Result<&'static str, Refused> {
        let row = self.rows.iter().find(|r| r.id == id);
        let row = row.ok_or(Refused::NoProvider(NoProvider))?;
        let auth = auth_override.or_else(|| self.auth.get(id).copied());
        match ai::usable(row, auth, self.keys.get(id).copied()) {
            Ok(()) => Ok(row.id),
            Err(why) => Err(Refused::Unusable { id: row.id, why }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Badge, Login, Plan};
    use Login::{CheckFailed, Expired, LoggedIn, LoggedOut};

    fn row(id: &'static str, installed: bool, login: Login) -> StatusRow {
        StatusRow {
            id,
            installed,
            login,
            plan: Plan::Paid,
            image_input: id != "agy",
        }
    }

    const NO_PROVIDER: Result<&str, Refused> = Err(Refused::NoProvider(NoProvider));

    fn unusable(id: &'static str, why: Unusable) -> Result<&'static str, Refused> {
        Err(Refused::Unusable { id, why })
    }

    /// 판정 입력 묶음. `api` 에 든 id 는 API 키 방식, `keys` 에 없는 id 는 키 없음.
    struct Fixture {
        rows: Vec<StatusRow>,
        order: Vec<String>,
        auth: BTreeMap<String, AuthKind>,
        keys: BTreeMap<String, KeyState>,
    }

    impl Fixture {
        fn new(
            rows: &[StatusRow],
            order: &[&str],
            api: &[&str],
            keys: &[(&str, KeyState)],
        ) -> Self {
            let kind = |id: &str| match api.contains(&id) {
                true => AuthKind::ApiKey,
                false => AuthKind::Account,
            };
            Self {
                rows: rows.to_vec(),
                order: order.iter().map(|s| s.to_string()).collect(),
                auth: order.iter().map(|id| (id.to_string(), kind(id))).collect(),
                keys: keys.iter().map(|(id, k)| (id.to_string(), *k)).collect(),
            }
        }

        fn p(&self) -> Providers<'_> {
            Providers {
                rows: &self.rows,
                order: &self.order,
                auth: &self.auth,
                keys: &self.keys,
            }
        }
    }

    const ORDER: [&str; 3] = ["claude", "codex", "agy"];

    /// spec F6 예시: Claude 로그인 만료 · Codex 한도 소진(현재, 로그인 됨) · Gemini 로그인됨.
    fn f6_example() -> Fixture {
        let rows = [
            row("claude", true, Expired),
            row("codex", true, LoggedIn),
            row("agy", true, LoggedIn),
        ];
        Fixture::new(&rows, &ORDER, &[], &[])
    }

    #[test]
    fn t5_7_no_usable_provider_is_no_provider() {
        let rows = [
            row("claude", true, Expired),
            row("codex", false, LoggedOut),
            row("agy", true, CheckFailed),
        ];
        let f = Fixture::new(&rows, &ORDER, &[], &[]);
        assert_eq!(f.p().resolve(AUTO, None), NO_PROVIDER);
        let no_rows = Fixture::new(&[], &ORDER, &[], &[]);
        assert_eq!(no_rows.p().resolve(AUTO, None), NO_PROVIDER);
    }

    /// 다른 제공자(agy)를 쓸 수 있어도 직접 고른 제공자만 보고 이유를 알린다. 자동은 agy 로 간다.
    #[test]
    fn t5_11_named_unusable_provider_is_refused_with_reason() {
        use KeyState::{Locked, Missing, Readable};
        let (yes, no) = (true, false);
        let free = "무료 계정 사용 불가";
        // (설치, 로그인, 계정, API 키 방식, 키) → 상태 글자.
        let table = [
            (no, LoggedOut, Plan::Unknown, no, Missing, "미설치"),
            (yes, LoggedIn, Plan::Paid, yes, Missing, "API 키 없음"),
            (yes, LoggedIn, Plan::Paid, yes, Locked, "API 키 잠김"),
            (yes, CheckFailed, Plan::Paid, yes, Readable, "확인 실패"),
            (yes, Expired, Plan::Paid, no, Readable, "로그인 만료"),
            (yes, LoggedOut, Plan::Unknown, no, Missing, "로그인 안 됨"),
            (yes, LoggedIn, Plan::Free, no, Readable, free),
        ];
        for (installed, login, plan, api, key, status) in table {
            let claude = StatusRow {
                plan,
                ..row("claude", installed, login)
            };
            let rows = [claude, row("agy", true, LoggedIn)];
            let api_ids: &[&str] = if api { &["claude"] } else { &[] };
            let f = Fixture::new(&rows, &ORDER, api_ids, &[("claude", key)]);
            let err = f.p().resolve("claude", None).expect_err(status).app_error();
            let want = format!("E_PROVIDER_UNUSABLE: Claude를 사용할 수 없습니다: {status}");
            assert_eq!(err.to_string(), want);
            assert_eq!(f.p().resolve(AUTO, None), Ok("agy"), "{status}");
        }
        let none = Refused::NoProvider(NoProvider).app_error();
        assert_eq!(none, AppError::new(ErrorCode::NoProvider, &[]));
    }

    /// "API 키로 재시도": 설정이 계정 로그인이어도 그 요청만 API 키 방식으로 판정한다.
    #[test]
    fn t5_11_api_key_override_judges_this_request_by_key() {
        let key = Some(AuthKind::ApiKey);
        let rows = [row("claude", true, Expired), row("agy", true, LoggedIn)];
        for (state, want) in [
            (KeyState::Readable, Ok("claude")),
            (KeyState::Locked, unusable("claude", Unusable::KeyLocked)),
            (KeyState::Missing, unusable("claude", Unusable::KeyMissing)),
        ] {
            let f = Fixture::new(&rows, &ORDER, &[], &[("claude", state)]);
            assert_eq!(f.p().resolve("claude", key), want);
            let account = unusable("claude", Unusable::Expired);
            assert_eq!(f.p().resolve("claude", None), account, "{state:?}");
        }
    }

    #[test]
    fn auto_follows_order_and_matches_overview_badge() {
        let f = f6_example();
        assert_eq!(f.p().resolve(AUTO, None), Ok("codex"));
        let reordered = Fixture::new(&f.rows, &["agy", "claude", "codex"], &[], &[]);
        assert_eq!(reordered.p().resolve(AUTO, None), Ok("agy"));
        // API 키 방식+키 → 로그아웃이어도 사용 가능. 키를 읽을 수 없으면 로그인돼 있어도 사용 불가.
        let rows = [row("claude", true, LoggedOut), row("codex", true, LoggedIn)];
        let key = |k| [("claude", k)];
        let keyed = Fixture::new(&rows, &ORDER, &["claude"], &key(KeyState::Readable));
        let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
        let keyless = Fixture::new(&rows, &ORDER, &["claude"], &[]);
        let locked = Fixture::new(&rows, &ORDER, &["claude"], &key(KeyState::Locked));
        assert_eq!(keyed.p().resolve(AUTO, None), Ok("claude"));
        assert_eq!(keyless.p().resolve(AUTO, None), Ok("codex"));
        assert_eq!(locked.p().resolve(AUTO, None), Ok("codex"));
        for f in [f6_example(), reordered, keyed, keyless, locked] {
            let ov = ai::overview(Some(&f.rows), &f.order, &f.auth, &f.keys);
            let auto = f.p().resolve(AUTO, None);
            assert_eq!(ov.badge, auto.map_or(Badge::None, Badge::Provider));
        }
    }

    #[test]
    fn named_provider_must_be_usable() {
        let f = f6_example();
        let expired = unusable("claude", Unusable::Expired);
        assert_eq!(f.p().resolve("agy", None), Ok("agy"));
        assert_eq!(f.p().resolve("claude", None), expired);
        assert_eq!(f.p().resolve("unknown", None), NO_PROVIDER);
    }

    #[test]
    fn t6_4_retry_other_is_first_usable_except_current() {
        let f = f6_example();
        assert_eq!(f.p().retry_other("codex"), Some("agy"));
        assert_eq!(f.p().retry_other("agy"), Some("codex"));
        let all = Fixture::new(&ORDER.map(|id| row(id, true, LoggedIn)), &ORDER, &[], &[]);
        assert_eq!(all.p().retry_other("claude"), Some("codex"));
        assert_eq!(all.p().retry_other("codex"), Some("claude"));
    }

    #[test]
    fn t6_5_no_other_usable_hides_button() {
        let rows = [
            row("claude", true, Expired),
            row("codex", true, LoggedIn),
            row("agy", false, LoggedOut),
        ];
        let f = Fixture::new(&rows, &ORDER, &[], &[]);
        assert_eq!(f.p().retry_other("codex"), None);
    }

    #[test]
    fn t6_6_retry_key_shown_only_for_login_or_limit_on_account_with_key() {
        use Cause::*;
        let causes = [
            CliMissing,
            Login,
            Limit,
            BadResponse,
            Timeout,
            Key,
            Cli,
            Cancelled,
        ];
        let rows = [row("claude", true, Expired)];
        // (API 키 방식, 키 상태) → Login·Limit 일 때 표시 여부.
        for (api, key, want) in [
            (false, KeyState::Readable, true),
            (false, KeyState::Missing, false),
            (false, KeyState::Locked, false),
            (true, KeyState::Readable, false),
            (true, KeyState::Missing, false),
        ] {
            let api_ids: &[&str] = if api { &["claude"] } else { &[] };
            let f = Fixture::new(&rows, &ORDER, api_ids, &[("claude", key)]);
            for cause in causes {
                let expect = want && matches!(cause, Login | Limit);
                let case = (api, key, cause);
                assert_eq!(f.p().retry_key("claude", cause), expect, "{case:?}");
            }
        }
    }
}
