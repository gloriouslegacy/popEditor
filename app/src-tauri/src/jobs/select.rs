// jobs select: 제공자 결정·다른 제공자 재시도 대상·API 키 재시도 표시 조건(spec F5·F6, 순수).
// 설정 값은 호출자가 ai::overview 와 같은 모양(우선순위·인증 방식·키 상태)으로 바꿔 넘긴다. 상태 행은 캐시 값.
use std::collections::BTreeMap;

use super::{Cause, NoProvider};
use crate::ai::{self, keys::KeyState, AuthKind, StatusRow};

/// 요청의 제공자 값 중 자동(F2 기본 제공자).
pub(crate) const AUTO: &str = "auto";

/// 제공자를 정하지 못한 이유. 명령 경계에서 AppError 로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// 자동인데 사용 가능한 제공자가 없거나, 상태 행에 없는 id.
    NoProvider(NoProvider),
    /// 직접 고른 제공자가 사용 불가(spec F5 E_PROVIDER_UNUSABLE). `reason` 은 `ai::usable` 의 이유 코드.
    Unusable {
        id: &'static str,
        reason: &'static str,
    },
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
    pub(crate) fn resolve(&self, requested: &str) -> Result<&'static str, Refused> {
        if requested != AUTO {
            return self.check(requested);
        }
        let mut order = self.order.iter();
        order
            .find_map(|id| self.check(id).ok())
            .ok_or(Refused::NoProvider(NoProvider))
    }

    /// "다른 제공자로 재시도" 대상 = 현재를 뺀 우선순위상 첫 사용 가능. None 이면 버튼을 숨긴다.
    pub(crate) fn retry_other(&self, current: &str) -> Option<&'static str> {
        self.order
            .iter()
            .filter(|id| *id != current)
            .find_map(|id| self.check(id).ok())
    }

    /// "API 키로 재시도" 표시 = 원인 E_LOGIN·E_LIMIT ∧ 현재 인증 방식 계정 로그인 ∧ 그 제공자의 키를 읽을 수 있음.
    pub(crate) fn retry_key(&self, current: &str, cause: Cause) -> bool {
        matches!(cause, Cause::Login | Cause::Limit)
            && self.auth.get(current) != Some(&AuthKind::ApiKey)
            && self.keys.get(current) == Some(&KeyState::Readable)
    }

    /// 사용 가능한 행이면 그 id(overview 와 같은 판정).
    fn check(&self, id: &str) -> Result<&'static str, Refused> {
        let row = self.rows.iter().find(|r| r.id == id);
        let row = row.ok_or(Refused::NoProvider(NoProvider))?;
        match ai::usable(row, self.auth.get(id).copied(), self.keys.get(id).copied()) {
            Ok(()) => Ok(row.id),
            Err(why) => Err(Refused::Unusable {
                id: row.id,
                reason: why.code(),
            }),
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

    fn unusable(id: &'static str, reason: &'static str) -> Result<&'static str, Refused> {
        Err(Refused::Unusable { id, reason })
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
        assert_eq!(f.p().resolve(AUTO), NO_PROVIDER);
        let no_rows = Fixture::new(&[], &ORDER, &[], &[]);
        assert_eq!(no_rows.p().resolve(AUTO), NO_PROVIDER);
    }

    /// 다른 제공자(agy)를 쓸 수 있어도 직접 고른 제공자만 보고 이유를 알린다. 자동은 agy 로 간다.
    #[test]
    fn t5_11_named_unusable_provider_is_refused_with_reason() {
        use KeyState::{Locked, Missing, Readable};
        let (yes, no) = (true, false);
        // (설치, 로그인, 계정, API 키 방식, 키) → 이유.
        let table = [
            (no, LoggedOut, Plan::Unknown, no, Missing, "notInstalled"),
            (yes, LoggedIn, Plan::Paid, yes, Missing, "keyMissing"),
            (yes, LoggedIn, Plan::Paid, yes, Locked, "keyLocked"),
            (yes, CheckFailed, Plan::Paid, yes, Readable, "checkFailed"),
            (yes, Expired, Plan::Paid, no, Readable, "expired"),
            (yes, LoggedOut, Plan::Unknown, no, Missing, "loggedOut"),
            (yes, LoggedIn, Plan::Free, no, Readable, "freePlan"),
        ];
        for (installed, login, plan, api, key, reason) in table {
            let claude = StatusRow {
                plan,
                ..row("claude", installed, login)
            };
            let rows = [claude, row("agy", true, LoggedIn)];
            let api_ids: &[&str] = if api { &["claude"] } else { &[] };
            let f = Fixture::new(&rows, &ORDER, api_ids, &[("claude", key)]);
            assert_eq!(f.p().resolve("claude"), unusable("claude", reason));
            assert_eq!(f.p().resolve(AUTO), Ok("agy"), "{reason}");
        }
    }

    #[test]
    fn auto_follows_order_and_matches_overview_badge() {
        let f = f6_example();
        assert_eq!(f.p().resolve(AUTO), Ok("codex"));
        let reordered = Fixture::new(&f.rows, &["agy", "claude", "codex"], &[], &[]);
        assert_eq!(reordered.p().resolve(AUTO), Ok("agy"));
        // API 키 방식+키 → 로그아웃이어도 사용 가능. 키를 읽을 수 없으면 로그인돼 있어도 사용 불가.
        let rows = [row("claude", true, LoggedOut), row("codex", true, LoggedIn)];
        let key = |k| [("claude", k)];
        let keyed = Fixture::new(&rows, &ORDER, &["claude"], &key(KeyState::Readable));
        let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
        let keyless = Fixture::new(&rows, &ORDER, &["claude"], &[]);
        let locked = Fixture::new(&rows, &ORDER, &["claude"], &key(KeyState::Locked));
        assert_eq!(keyed.p().resolve(AUTO), Ok("claude"));
        assert_eq!(keyless.p().resolve(AUTO), Ok("codex"));
        assert_eq!(locked.p().resolve(AUTO), Ok("codex"));
        for f in [f6_example(), reordered, keyed, keyless, locked] {
            let ov = ai::overview(Some(&f.rows), &f.order, &f.auth, &f.keys);
            let want = f.p().resolve(AUTO).map_or(Badge::None, Badge::Provider);
            assert_eq!(ov.badge, want);
        }
    }

    #[test]
    fn named_provider_must_be_usable() {
        let f = f6_example();
        assert_eq!(f.p().resolve("agy"), Ok("agy"));
        assert_eq!(f.p().resolve("claude"), unusable("claude", "expired"));
        assert_eq!(f.p().resolve("unknown"), NO_PROVIDER);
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
