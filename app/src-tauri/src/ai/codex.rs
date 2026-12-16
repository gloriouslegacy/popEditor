// codex: `login status` 의 종료 코드와 `Not logged in` 문구로 판별(ai-cli.md 실측). 계정 종류는 알 수 없다.
use std::ffi::OsString;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::model::{Effort, ModelChoice};
use super::provider::{
    classify_failure, CliOutput, Login, Phrases, Plan, Provider, ProviderSpec, RunErrorKind,
    RunRequest, SCHEMA_FILE,
};

/// 모델 `-m <id>`·강도 `-c model_reasoning_effort=<값>`(spec F2 2026-12-17, 사용자 PC 실측).
pub(super) fn model_args(choice: &ModelChoice) -> Vec<OsString> {
    let model = choice.model.map(|m| ["-m".into(), m.into()]);
    let effort = choice.effort.map(|e| {
        [
            "-c".into(),
            format!("model_reasoning_effort={}", e.as_str()).into(),
        ]
    });
    model.into_iter().chain(effort).flatten().collect()
}

/// 모델 목록 명령의 고정 인자(spec F2 2026-12-17).
pub(super) const MODELS_ARGS: [&str; 2] = ["debug", "models"];

/// `codex debug models` stdout → (slug, display_name, 지원 강도) 목록(spec F2 2026-12-17).
/// `visibility == "list"` 만·받은 순서·앞에서 `max` 개까지·같은 강도는 한 번만, JSON 이 깨지면 빈 목록.
/// slug·이름 규칙·겹친 slug·개수 상한은 `fetched` 가 agy 목록과 같은 규칙으로 거른다(slug 는 argv 로 감).
pub(super) fn models(stdout: &str, max: usize) -> Vec<(String, String, Vec<Effort>)> {
    let Ok(root) = serde_json::from_str::<Value>(stdout) else {
        return Vec::new();
    };
    (root["models"].as_array().into_iter().flatten())
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| {
            let id = m["slug"].as_str()?;
            let name = m["display_name"].as_str()?;
            let levels = m["supported_reasoning_levels"].as_array();
            let efforts = (levels.into_iter().flatten())
                .filter_map(|l| Effort::deserialize(&l["effort"]).ok())
                .fold(Vec::new(), |mut v, e| {
                    if !v.contains(&e) {
                        v.push(e);
                    }
                    v
                });
            Some((id.to_owned(), name.to_owned(), efforts))
        })
        .take(max)
        .collect()
}

pub(super) struct Codex;

impl Provider for Codex {
    fn spec(&self) -> &'static ProviderSpec {
        &super::CODEX
    }

    fn status_args(&self) -> &'static [&'static str] {
        &["login", "status"]
    }

    fn parse_status(&self, out: &CliOutput, _now: DateTime<Utc>) -> (Login, Plan) {
        let not_logged_in = |s: &str| s.contains("Not logged in");
        let login = match out.code {
            _ if out.too_large() => Login::CheckFailed,
            Some(0) => Login::LoggedIn,
            Some(1) if not_logged_in(&out.stdout) || not_logged_in(&out.stderr) => Login::LoggedOut,
            _ => Login::CheckFailed,
        };
        (login, Plan::Unknown)
    }

    // 프롬프트 인자를 주지 않으면 stdin 을 읽는다 [추정 — 단계 7]. 작업 폴더는 git 저장소가 아니라서
    // `--skip-git-repo-check`(저장소 확인만 끔, 샌드박스는 그대로) [추정 — 단계 7]. `-i` 는 가변 인자라 맨 끝.
    fn run_args(&self, req: &RunRequest) -> Vec<OsString> {
        let mut args: Vec<OsString> = FIXED.map(OsString::from).into();
        args.push(req.workdir.join(SCHEMA_FILE).into());
        for a in &req.attachments {
            args.push("-i".into());
            args.push(a.clone().into());
        }
        args
    }

    // 모델·강도는 `exec` 하위 명령의 옵션이라 그 바로 뒤에 둔다.
    fn cli_args(&self, model: Vec<OsString>, req: &RunRequest) -> Vec<OsString> {
        let mut args = self.run_args(req);
        args.splice(1..1, model);
        args
    }

    // JSONL 마지막 `item.completed` 의 agent_message 본문 [추정 — 단계 7].
    fn extract_payload(&self, stdout: &str) -> Result<String, &'static str> {
        events(stdout)
            .filter(|e| e["type"] == "item.completed" && e["item"]["type"] == "agent_message")
            .filter_map(|e| e["item"]["text"].as_str().map(str::to_owned))
            .last()
            .ok_or("no agent message")
    }

    fn classify(&self, out: &CliOutput) -> RunErrorKind {
        classify_failure(out, reported(&out.stdout).as_deref(), &PHRASES)
    }
}

// `--ephemeral`(세션 파일 안 남김)·`-s read-only`(쓰기 금지 샌드박스)는 문서 근거 [추정 — 단계 7].
const FIXED: [&str; 7] = [
    "exec",
    "--json",
    "--skip-git-repo-check",
    "--ephemeral",
    "-s",
    "read-only",
    "--output-schema",
];

// 한도 문구는 U+2019·ASCII 아포스트로피 둘 다 걸리도록 그 뒤만 본다. `401 Unauthorized` 실측, 나머지 [추정].
const PHRASES: Phrases = Phrases {
    limit: &["hit your usage limit"],
    auth: &[
        "401 unauthorized",
        "not logged in",
        "access token could not be refreshed",
        "refresh token has expired",
        "refresh token was already used",
        "refresh token was revoked",
        "please sign in again",
        "please log out and sign in again",
    ],
};

fn events(stdout: &str) -> impl Iterator<Item = Value> + '_ {
    stdout.lines().filter_map(|l| serde_json::from_str(l).ok())
}

// 마지막 `error` 이벤트의 message 또는 `turn.failed` 의 error.message [추정 — 단계 7].
fn reported(stdout: &str) -> Option<String> {
    events(stdout)
        .filter_map(|e| match e["type"].as_str() {
            Some("error") => e["message"].as_str().map(str::to_owned),
            Some("turn.failed") => e["error"]["message"].as_str().map(str::to_owned),
            _ => None,
        })
        .last()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(code: Option<i32>, stdout: &str, stderr: &str) -> Login {
        let (login, plan) = Codex.parse_status(&CliOutput::new(code, stdout, stderr), Utc::now());
        assert_eq!(plan, Plan::Unknown);
        login
    }

    #[test]
    fn exit_code_and_text_table() {
        let other = "Error: failed to read auth.json\n";
        assert_eq!(parse(Some(0), "Logged in\n", ""), Login::LoggedIn);
        assert_eq!(parse(Some(1), "Not logged in\n", ""), Login::LoggedOut);
        assert_eq!(parse(Some(1), "", "Not logged in\n"), Login::LoggedOut);
        assert_eq!(parse(Some(1), "", other), Login::CheckFailed);
        assert_eq!(parse(Some(2), "Not logged in\n", ""), Login::CheckFailed);
        assert_eq!(parse(None, "Not logged in\n", ""), Login::CheckFailed);
    }

    #[test]
    fn run_args_schema_file_and_images_last() {
        let mut req = RunRequest {
            workdir: "/w".into(),
            schema: "{}".into(),
            attachments: vec![],
        };
        let mut want: Vec<OsString> = [
            "exec",
            "--json",
            "--skip-git-repo-check",
            "--ephemeral",
            "-s",
            "read-only",
            "--output-schema",
        ]
        .map(OsString::from)
        .into();
        want.push(req.workdir.join("schema.json").into());
        assert_eq!(Codex.run_args(&req), want);
        req.attachments = vec!["a1.png".into(), "a2.jpg".into()];
        want.extend(["-i", "a1.png", "-i", "a2.jpg"].map(OsString::from));
        let got = Codex.run_args(&req);
        assert_eq!(got, want);
        assert!(!got.contains(&"danger-full-access".into()));
    }

    /// 모델·강도 인자는 `exec` 바로 뒤, 비운 값은 인자 없음.
    #[test]
    fn model_args_follow_exec() {
        use super::super::model::Effort;
        let req = RunRequest {
            workdir: "/w".into(),
            schema: "{}".into(),
            attachments: vec![],
        };
        let argv = |model, effort| Codex.cli_args(model_args(&ModelChoice { model, effort }), &req);
        let both = argv(Some("gpt-6-luna"), Some(Effort::Medium));
        let head = [
            "exec",
            "-m",
            "gpt-6-luna",
            "-c",
            "model_reasoning_effort=medium",
            "--json",
        ];
        assert_eq!(both[..6], head.map(OsString::from));
        let model = ["exec", "-m", "gpt-6-luna", "--json"].map(OsString::from);
        assert_eq!(argv(Some("gpt-6-luna"), None)[..4], model);
        let effort = ["exec", "-c", "model_reasoning_effort=max", "--json"].map(OsString::from);
        assert_eq!(argv(None, Some(Effort::Max))[..4], effort);
        assert_eq!(argv(None, None), Codex.run_args(&req));
    }

    const STARTED: &str = r#"{"type":"thread.started","thread_id":"t"}"#;

    fn message(text: &str) -> String {
        format!(r#"{{"type":"item.completed","item":{{"type":"agent_message","text":{text:?}}}}}"#)
    }

    #[test]
    fn payload_is_last_agent_message() {
        let (m1, m2) = (message("first"), message(r#"{"designs":[]}"#));
        let jsonl = format!("{STARTED}\n{m1}\nnoise\n{m2}\n{{\"type\":\"turn.completed\"}}\n");
        assert_eq!(Codex.extract_payload(&jsonl).unwrap(), r#"{"designs":[]}"#);
        assert!(Codex.extract_payload(&format!("{STARTED}\n")).is_err());
        assert!(Codex.extract_payload("").is_err());
    }

    #[test]
    fn classify_table() {
        use RunErrorKind::*;
        // 한도 문구: 실제(U+2019)·ASCII. 401 은 실측 문구 본뜸.
        let curly = r#"{"type":"error","message":"You’ve hit your usage limit. Upgrade to Pro"}"#;
        let ascii = "ERROR: You've hit your usage limit. Try again later.\n";
        let unauthorized = "ERROR: unexpected status 401 Unauthorized: Missing bearer\n";
        let failed = r#"{"type":"turn.failed","error":{"message":"stream disconnected"}}"#;
        let cli = |d: &str| Cli {
            detail: Some(d.into()),
        };
        // (종료, stdout, stderr, 원인)
        let cases = [
            (Some(1), curly, "", Limit),
            (Some(1), "", ascii, Limit),
            (Some(1), "", unauthorized, Login),
            (Some(1), "Not logged in\n", "", Login),
            (Some(0), failed, "", cli("stream disconnected")),
            (Some(1), STARTED, "boom\n", cli("boom")),
            (Some(0), STARTED, "", BadEnvelope),
        ];
        for (code, stdout, stderr, want) in cases {
            let out = CliOutput::new(code, stdout, stderr);
            assert_eq!(Codex.classify(&out), want, "{stdout}{stderr}");
        }
    }

    #[test]
    fn expired_login_lines_are_login_only_on_failure() {
        for line in [
            "Your access token could not be refreshed.",
            "Your refresh token has expired.",
            "Your refresh token was already used.",
            "Your refresh token was revoked.",
            "Please sign in again.",
            "Please log out and sign in again.",
        ] {
            let failed = CliOutput::new(Some(1), STARTED, line);
            assert_eq!(Codex.classify(&failed), RunErrorKind::Login, "{line}");
            let ok = message(line);
            assert_eq!(Codex.extract_payload(&ok).unwrap(), line);
            let ok = CliOutput::new(Some(0), &ok, "");
            assert_eq!(Codex.classify(&ok), RunErrorKind::BadEnvelope, "{line}");
        }
    }

    const MODELS: &str = r#"{"client_version":"0.178.0","models":[
        {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","visibility":"list","priority":1,
         "default_reasoning_level":"medium","base_instructions":"You are Codex.\nBe brief.",
         "supported_reasoning_levels":[{"effort":"low","description":"a"},{"effort":"medium","description":"b"},
           {"effort":"high","description":"c"},{"effort":"xhigh","description":"d"},{"effort":"max","description":"e"}]},
        {"slug":"codex-auto-review","display_name":"Auto Review","visibility":"hide",
         "supported_reasoning_levels":[{"effort":"low","description":"a"}]},
        {"slug":"gpt-6.2-sol","display_name":"GPT-6.2-Sol","visibility":"list",
         "supported_reasoning_levels":[{"effort":"ultra"},{"effort":"high"},{"effort":"persistent"},
           {"effort":"low"},{"effort":"high"},{"effort":"turbo"},{"effort":7}]},
        {"slug":"gpt-ultra","display_name":"Ultra Only","visibility":"list",
         "supported_reasoning_levels":[{"effort":"ultra","description":"u"}]},
        {"display_name":"No Slug","visibility":"list","supported_reasoning_levels":[]},
        {"slug":"-m","display_name":"Dash","visibility":"list"},
        {"slug":"gpt 6","display_name":"Space","visibility":"list"},
        {"slug":"gpt-6-luna","display_name":"Duplicate","visibility":"list"},
        {"slug":"gpt-5.6-luna","display_name":"Bad\nName","visibility":"list"}
    ]}"#;

    /// 숨김·slug 나 이름 없는 항목만 여기서 버리고, 규칙·겹침 거르기는 `fetched` 몫이라 그대로 넘긴다.
    #[test]
    fn models_keep_listed_items_in_order_with_unique_efforts() {
        use Effort::*;
        let got = models(MODELS, usize::MAX);
        assert_eq!(models(MODELS, 2)[..], got[..2]);
        let all = vec![Low, Medium, High, Xhigh, Max];
        let head = [
            ("gpt-6-luna", "GPT-6-Luna", all),
            ("gpt-6.2-sol", "GPT-6.2-Sol", vec![High, Low]),
            ("gpt-ultra", "Ultra Only", vec![]),
        ]
        .map(|(id, name, efforts)| (id.to_owned(), name.to_owned(), efforts));
        assert_eq!(got[..3], head);
        let rest: Vec<_> = got[3..].iter().map(|m| m.0.as_str()).collect();
        assert_eq!(rest, ["-m", "gpt 6", "gpt-6-luna", "gpt-5.6-luna"]);
    }

    #[test]
    fn models_broken_or_missing_list_is_empty() {
        let cut = r#"{"models":[{"slug":"a""#;
        for raw in [
            "",
            "not json",
            cut,
            r#"{"data":[]}"#,
            r#"{"models":{"slug":"a"}}"#,
        ] {
            assert!(models(raw, usize::MAX).is_empty(), "{raw}");
        }
    }

    #[test]
    fn limit_wins_over_login_phrase() {
        let both = "Please sign in again.\nYou've hit your usage limit.\n";
        let out = CliOutput::new(Some(1), "", both);
        assert_eq!(Codex.classify(&out), RunErrorKind::Limit);
    }
}
