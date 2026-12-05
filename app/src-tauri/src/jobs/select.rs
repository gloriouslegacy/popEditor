// jobs select: 제공자 결정·다른 제공자 재시도 대상·API 키 재시도 표시 조건(spec F5·F6, 순수).
// 설정 값은 호출자가 ai::overview 와 같은 모양(우선순위·인증 방식·키 저장 여부)으로 바꿔 넘긴다. 상태 행은 캐시 값.
use std::collections::BTreeMap;

use super::{Cause, NoProvider};
use crate::ai::{self, AuthKind, StatusRow};

/// 요청의 제공자 값 중 자동(F2 기본 제공자).
pub(crate) const AUTO: &str = "auto";

/// 판정 입력. `auth`·`has_key` 에 없는 id 는 계정 로그인·키 없음.
pub(crate) struct Providers<'a> {
    pub rows: &'a [StatusRow],
    pub order: &'a [String],
    pub auth: &'a BTreeMap<String, AuthKind>,
    pub has_key: &'a BTreeMap<String, bool>,
}

impl Providers<'_> {
    /// 요청 `"auto"` → 우선순위상 첫 사용 가능(F2 기본 제공자와 같은 판정), 지정 id → 그 행이 사용 가능해야 한다.
    pub(crate) fn resolve(&self, requested: &str) -> Result<&'static str, NoProvider> {
        let found = if requested == AUTO {
            self.order.iter().find_map(|id| self.usable(id))
        } else {
            self.usable(requested)
        };
        found.ok_or(NoProvider)
    }

    /// "다른 제공자로 재시도" 대상 = 현재를 뺀 우선순위상 첫 사용 가능. None 이면 버튼을 숨긴다.
    pub(crate) fn retry_other(&self, current: &str) -> Option<&'static str> {
        self.order
            .iter()
            .filter(|id| *id != current)
            .find_map(|id| self.usable(id))
    }

    /// "API 키로 재시도" 표시 = 원인 E_LOGIN·E_LIMIT ∧ 현재 인증 방식 계정 로그인 ∧ 그 제공자에 키 저장됨.
    pub(crate) fn retry_key(&self, current: &str, cause: Cause) -> bool {
        matches!(cause, Cause::Login | Cause::Limit)
            && self.auth.get(current) != Some(&AuthKind::ApiKey)
            && self.has_key(current)
    }

    fn has_key(&self, id: &str) -> bool {
        self.has_key.get(id).copied().unwrap_or(false)
    }

    /// 사용 가능한 행이면 그 id. API 키 방식이어도 키가 없으면 계정 로그인으로 본다(overview 와 같음).
    fn usable(&self, id: &str) -> Option<&'static str> {
        let api_key = self.auth.get(id) == Some(&AuthKind::ApiKey) && self.has_key(id);
        let row = self.rows.iter().find(|r| r.id == id)?;
        ai::usable(row, api_key).then_some(row.id)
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

    /// 판정 입력 묶음. `api` 에 든 id 는 API 키 방식, `keys` 에 든 id 는 키 저장됨.
    struct Fixture {
        rows: Vec<StatusRow>,
        order: Vec<String>,
        auth: BTreeMap<String, AuthKind>,
        has_key: BTreeMap<String, bool>,
    }

    impl Fixture {
        fn new(rows: &[StatusRow], order: &[&str], api: &[&str], keys: &[&str]) -> Self {
            let kind = |id: &str| match api.contains(&id) {
                true => AuthKind::ApiKey,
                false => AuthKind::Account,
            };
            Self {
                rows: rows.to_vec(),
                order: order.iter().map(|s| s.to_string()).collect(),
                auth: order.iter().map(|id| (id.to_string(), kind(id))).collect(),
                has_key: keys.iter().map(|id| (id.to_string(), true)).collect(),
            }
        }

        fn p(&self) -> Providers<'_> {
            Providers {
                rows: &self.rows,
                order: &self.order,
                auth: &self.auth,
                has_key: &self.has_key,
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
        assert_eq!(f.p().resolve(AUTO), Err(NoProvider));
        for id in ORDER {
            assert_eq!(f.p().resolve(id), Err(NoProvider), "{id}");
        }
        let no_rows = Fixture::new(&[], &ORDER, &[], &[]);
        assert_eq!(no_rows.p().resolve(AUTO), Err(NoProvider));
    }

    #[test]
    fn auto_follows_order_and_matches_overview_badge() {
        let f = f6_example();
        assert_eq!(f.p().resolve(AUTO), Ok("codex"));
        let reordered = Fixture::new(&f.rows, &["agy", "claude", "codex"], &[], &[]);
        assert_eq!(reordered.p().resolve(AUTO), Ok("agy"));
        // API 키 방식+키 → 로그아웃이어도 사용 가능. 키가 없으면 계정 로그인으로 본다.
        let rows = [row("claude", true, LoggedOut), row("codex", true, LoggedIn)];
        let keyed = Fixture::new(&rows, &ORDER, &["claude"], &["claude"]);
        let keyless = Fixture::new(&rows, &ORDER, &["claude"], &[]);
        assert_eq!(keyed.p().resolve(AUTO), Ok("claude"));
        assert_eq!(keyless.p().resolve(AUTO), Ok("codex"));
        for f in [f6_example(), reordered, keyed, keyless] {
            let ov = ai::overview(Some(&f.rows), &f.order, &f.auth, &f.has_key);
            let want = f.p().resolve(AUTO).map_or(Badge::None, Badge::Provider);
            assert_eq!(ov.badge, want);
        }
    }

    #[test]
    fn named_provider_must_be_usable() {
        let f = f6_example();
        assert_eq!(f.p().resolve("agy"), Ok("agy"));
        assert_eq!(f.p().resolve("claude"), Err(NoProvider));
        assert_eq!(f.p().resolve("unknown"), Err(NoProvider));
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
        // (API 키 방식, 키 저장됨) → Login·Limit 일 때 표시 여부.
        for (api, key, want) in [
            (false, true, true),
            (false, false, false),
            (true, true, false),
            (true, false, false),
        ] {
            let api_ids: &[&str] = if api { &["claude"] } else { &[] };
            let key_ids: &[&str] = if key { &["claude"] } else { &[] };
            let f = Fixture::new(&rows, &ORDER, api_ids, key_ids);
            for cause in causes {
                let expect = want && matches!(cause, Login | Limit);
                let case = (api, key, cause);
                assert_eq!(f.p().retry_key("claude", cause), expect, "{case:?}");
            }
        }
    }
}
