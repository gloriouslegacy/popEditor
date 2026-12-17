// ai: AI CLI 제공자(인프라층). 기능 표와 제공자별 상태 판별(spec F2, design/ai-cli.md).
mod agy;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "agy 등록부 저장·실행 인자(F18)가 부름")
)]
mod agy_split;
pub(crate) mod auth;
pub(crate) mod catalog;
mod claude;
mod codex;
pub(crate) mod conn;
mod discover;
mod exec;
#[cfg(test)]
pub(crate) mod fake_cli;
pub(crate) mod fetched;
mod http;
pub(crate) mod keys;
pub(crate) mod links;
pub(crate) mod model;
mod overview;
mod provider;
pub(crate) mod run;
mod run_error;
mod status;
pub(crate) mod usage;
mod workdir;

pub(crate) use http::skill_fetch as skill_source;
pub(crate) use overview::{board, Badge, Board, Inputs, Lamp, SubState};
#[cfg(test)]
pub(crate) use provider::{Login, Plan};
use provider::{Provider, ProviderSpec};
pub(crate) use provider::{RunErrorKind, RunRequest, SCHEMA_FILE};
pub(crate) use status::{StatusCache, StatusRow};

static CLAUDE: ProviderSpec = ProviderSpec {
    id: "claude",
    command: "claude",
    image_input: true,
};

static CODEX: ProviderSpec = ProviderSpec {
    id: "codex",
    command: "codex",
    image_input: true,
};

// 이미지 입력 [모름](C10) → 텍스트로 대체.
static AGY: ProviderSpec = ProviderSpec {
    id: "agy",
    command: "agy",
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
                (s.id, s.command, s.image_input)
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("claude", "claude", true),
                ("codex", "codex", true),
                ("agy", "agy", false),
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
                &["login", "--status"][..],
            ]
        );
    }
}
