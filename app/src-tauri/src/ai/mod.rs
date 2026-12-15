// ai: AI CLI 제공자(인프라층). 기능 표와 제공자별 상태 판별(spec F2, design/ai-cli.md).
mod agy;
pub(crate) mod auth;
pub(crate) mod catalog;
mod claude;
mod codex;
pub(crate) mod conn;
mod discover;
#[cfg_attr(not(test), allow(dead_code))] // ExecOutput.elapsed·취소 플래그는 F6 jobs 에서 사용
mod exec;
#[cfg(test)]
pub(crate) mod fake_cli;
#[cfg_attr(not(test), expect(dead_code, reason = "P14d 에서 씀"))]
pub(crate) mod fetched;
mod http;
pub(crate) mod keys;
pub(crate) mod links;
pub(crate) mod model;
mod overview;
mod provider;
#[cfg_attr(not(test), allow(dead_code))] // F6 jobs 에서 사용
pub(crate) mod run;
mod status;
pub(crate) mod usage;
mod workdir;

pub(crate) use overview::{
    board, compute as overview, usable, Badge, Board, Dot, Inputs, Lamp, SubState,
};
pub(crate) use provider::{Login, Plan, RunErrorKind, RunRequest, SCHEMA_FILE};
use provider::{Provider, ProviderSpec};
pub(crate) use status::{StatusCache, StatusRow};

static CLAUDE: ProviderSpec = ProviderSpec {
    id: "claude",
    display_name: "Claude",
    command: "claude",
    key_env: Some("ANTHROPIC_API_KEY"),
    image_input: true,
};

static CODEX: ProviderSpec = ProviderSpec {
    id: "codex",
    display_name: "ChatGPT/Codex",
    command: "codex",
    key_env: Some("OPENAI_API_KEY"),
    image_input: true,
};

// 키 env·이미지 입력 [모름](C10) → 키 방식 선택 불가·텍스트로 대체.
static AGY: ProviderSpec = ProviderSpec {
    id: "agy",
    display_name: "Gemini/Antigravity",
    command: "agy",
    key_env: None,
    image_input: false,
};

/// 기능 표. 순서 = 기본 우선순위.
pub(crate) static PROVIDERS: [&dyn Provider; 3] = [&claude::Claude, &codex::Codex, &agy::Agy];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_order_and_capabilities() {
        let rows: Vec<_> = PROVIDERS
            .iter()
            .map(|p| {
                let s = p.spec();
                (s.id, s.display_name, s.command, s.key_env, s.image_input)
            })
            .collect();
        let (ak, ok) = (Some("ANTHROPIC_API_KEY"), Some("OPENAI_API_KEY"));
        assert_eq!(
            rows,
            [
                ("claude", "Claude", "claude", ak, true),
                ("codex", "ChatGPT/Codex", "codex", ok, true),
                ("agy", "Gemini/Antigravity", "agy", None, false),
            ]
        );
    }

    #[test]
    fn status_args_per_provider() {
        let args: Vec<_> = PROVIDERS.iter().map(|p| p.status_args()).collect();
        assert_eq!(
            args,
            [
                &["auth", "status", "--json"][..],
                &["login", "status"][..],
                &["-p", "/model", "--output-format", "json"][..],
            ]
        );
    }
}
