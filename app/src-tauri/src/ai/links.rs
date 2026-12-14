// ai links: 화면이 고정 대상 이름으로 고르는 브라우저 주소와 그 허용 목록(design/connect.md V-6).
// 사용자 문자열을 주소에 잇지 않는다: 이름 → 상수 주소, `login:<연결>` 만 그 로그인 세션이 얻은 주소를 호스트로 검사한다.
use super::conn::{Group, CONNS};

/// 근거: usage = spec F12 ChatGPT 화면 지침, usage:<API 키 연결> = spec F13 링크 주소, source = 이 저장소,
/// install = design/ai-cli.md(Claude·agy 공식 설치).
const FIXED: [(&str, &str); 7] = [
    ("usage", "https://chatgpt.com/settings/usage"),
    ("usage:anthropic", "https://platform.claude.com/usage"),
    ("usage:openai", "https://platform.openai.com/usage"),
    ("usage:google", "https://aistudio.google.com/usage"),
    ("source", "https://github.com/gloriouslegacy/popEditor"),
    ("install:claude", "https://code.claude.com/docs/en/setup"),
    ("install:agy", "https://antigravity.google/cli/install"),
];

/// FIXED 주소의 호스트. API 접속 호스트가 아니라서 conn.rs 허용 목록에 넣지 않고 여기 둔다.
const FIXED_HOSTS: &[&str] = &[
    "chatgpt.com",
    "platform.claude.com",
    "platform.openai.com",
    "aistudio.google.com",
    "github.com",
    "code.claude.com",
    "antigravity.google",
];

/// claude CLI 가 출력하는 로그인 주소 호스트(connect.md V-7, 실측).
const CLAUDE_LOGIN_HOSTS: &[&str] = &["claude.ai", "claude.com"];

/// ChatGPT 계정 로그인(chatgpt·codex) 주소 호스트. conn 표의 api.openai.com 은 API 호출용이라 브라우저로 열지 않는다.
const CHATGPT_LOGIN_HOSTS: &[&str] = &["auth.openai.com"];

/// `target` 이 가리키는 열 수 있는 주소. `login:<연결>` 은 그 연결의 로그인 세션이 얻은 `login_url` 을 검사해 돌려준다.
/// 모르는 이름·주소 없음·허용 밖이면 None.
pub(crate) fn resolve<'a>(target: &str, login_url: Option<&'a str>) -> Option<&'a str> {
    let (url, hosts) = match target.strip_prefix("login:") {
        Some(conn) => (login_url?, login_hosts(conn)),
        None => (FIXED.iter().find(|(t, _)| *t == target)?.1, FIXED_HOSTS),
    };
    allowed(url, hosts).then_some(url)
}

/// 키 연결은 로그인이 없다. agy 는 로그인 버튼이 없어(V-7) conn 표의 빈 목록대로 막힌다.
fn login_hosts(conn: &str) -> &'static [&'static str] {
    match conn {
        "claude" => return CLAUDE_LOGIN_HOSTS,
        "chatgpt" | "codex" => return CHATGPT_LOGIN_HOSTS,
        _ => {}
    }
    (CONNS.iter())
        .find(|c| c.id == conn && c.group != Group::Key)
        .map_or(&[], |c| c.hosts)
}

/// https 이고 권한부가 허용 호스트와 글자 그대로 같아야 한다(userinfo·포트·대소문자 변형은 그래서 거부).
/// 보이는 ASCII 밖 글자(공백·제어·비ASCII)가 있거나 limits `linkUrlMaxBytes` 를 넘어도 거부.
fn allowed(url: &str, hosts: &[&str]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    url.len() <= popeditor_core::limits::get().link_url_max_bytes
        && url.bytes().all(|b| b.is_ascii_graphic())
        && hosts.contains(&authority)
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn fixed_names_give_https_urls() {
        let urls = ["usage", "source", "install:claude", "install:agy"].map(|t| resolve(t, None));
        assert_eq!(
            urls,
            [
                Some("https://chatgpt.com/settings/usage"),
                Some("https://github.com/gloriouslegacy/popEditor"),
                Some("https://code.claude.com/docs/en/setup"),
                Some("https://antigravity.google/cli/install"),
            ]
        );
    }

    #[test]
    fn key_connection_usage_pages_are_fixed() {
        for (target, url) in [
            ("usage:anthropic", "https://platform.claude.com/usage"),
            ("usage:openai", "https://platform.openai.com/usage"),
            ("usage:google", "https://aistudio.google.com/usage"),
        ] {
            assert_eq!(resolve(target, None), Some(url), "{target}");
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        let given = Some("https://chatgpt.com/settings/usage");
        for target in [
            "",
            "Usage",
            "usage ",
            "usage:",
            "usage:claude",
            "usage:chatgpt",
            "usage:openrouter",
            "usage:OpenAI",
            "usage:openai ",
            "install:",
            "install:codex",
            "install:anthropic",
            "login",
            "https://chatgpt.com/settings/usage",
        ] {
            assert_eq!(resolve(target, given), None, "{target:?}");
        }
    }

    #[test]
    fn login_url_on_allowed_host_is_returned() {
        for (target, url) in [
            (
                "login:claude",
                "https://claude.ai/oauth/authorize?code=true&state=s",
            ),
            ("login:claude", "https://claude.com/cai/oauth/authorize?x=1"),
            (
                "login:chatgpt",
                "https://auth.openai.com/oauth/authorize?a=b",
            ),
            (
                "login:openrouter",
                "https://openrouter.ai/auth?callback_url=x",
            ),
        ] {
            assert_eq!(resolve(target, Some(url)), Some(url), "{url}");
        }
    }

    #[test]
    fn login_url_outside_allow_list_is_rejected() {
        for url in [
            "http://claude.ai/oauth",
            "https://user@claude.ai/oauth",
            "https://claude.ai:443/oauth",
            "https://claude.ai:8443/oauth",
            "https://evil.example/oauth",
            "https://claude.ai.evil.example/",
            "https://evilclaude.ai/",
            "https://claude.ai\\@evil.example/",
            "https://CLAUDE.AI/oauth",
            "https://claude.ai/a b",
            "https://claude.ai/\n",
            "https://claude.ai/가",
            "file:///etc/passwd",
            "claude.ai/oauth",
        ] {
            assert_eq!(resolve("login:claude", Some(url)), None, "{url:?}");
        }
    }

    #[test]
    fn chatgpt_login_allows_only_auth_host() {
        let ok = "https://auth.openai.com/oauth/authorize";
        assert_eq!(resolve("login:chatgpt", Some(ok)), Some(ok));
        let api = "https://api.openai.com/oauth/authorize";
        assert_eq!(resolve("login:chatgpt", Some(api)), None);
    }

    #[test]
    fn url_length_limit_is_inclusive() {
        let base = "https://claude.ai/";
        let at = format!("{base}{}", "a".repeat(4096 - base.len()));
        assert_eq!(resolve("login:claude", Some(&at)), Some(at.as_str()));
        let over = format!("{at}a");
        assert_eq!(resolve("login:claude", Some(&over)), None);
    }

    #[test]
    fn login_without_url_or_known_hosts_is_rejected() {
        assert_eq!(resolve("login:claude", None), None);
        for (conn, url) in [
            ("codex", "https://api.openai.com/oauth"),
            ("agy", "https://claude.ai/oauth"),
            ("anthropic", "https://api.anthropic.com/"),
            ("google", "https://generativelanguage.googleapis.com/"),
            ("nope", "https://claude.ai/oauth"),
            ("", "https://claude.ai/oauth"),
        ] {
            assert_eq!(resolve(&format!("login:{conn}"), Some(url)), None, "{conn}");
        }
    }
}
