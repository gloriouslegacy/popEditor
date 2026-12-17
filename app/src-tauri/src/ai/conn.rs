// ai conn: 연결 7종 표(design/connect.md V-2). 한 줄 = 연결 하나, 표 순서 = 기본 순서(구독은 기본 우선순위).
// 구독 순서는 고정(claude→codex→agy)이고 저장하지 않는다(F22).
// id 는 project.json `lastProvider`·settings `models` 키로 저장되므로 바꾸지 않는다(2026-12-10 사용자 확정).
use serde::Serialize;
use std::sync::LazyLock;

/// 묶음: 구독·API 키·무료.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Group {
    Sub,
    Key,
    Free,
}

/// 전송: 설치된 CLI 실행 / 앱의 HTTPS 직접 호출.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Transport {
    Cli,
    Http,
}

/// 화면 DTO 로 그대로 보낼 수 있게 Serialize(비밀값 칸 없음).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Conn {
    pub id: &'static str,
    pub group: Group,
    pub transport: Transport,
    /// messages.ko.json 짧은 이름 키. 전체 이름은 `<키>_FULL`.
    pub label_key: &'static str,
    /// false 면 첨부 이미지를 텍스트 설명으로 대체.
    pub image_input: bool,
    /// 키를 두는 OS 키링 target(V-4). CLI 연결은 앱이 자격 증명을 두지 않아 None.
    pub key_target: Option<&'static str>,
    /// 허용 호스트(V-1 단일 원천). 운영 빌드는 https 만. CLI 연결은 앱이 직접 접속하지 않아 비움.
    pub hosts: &'static [&'static str],
}

pub(crate) static CONNS: [Conn; 7] = [
    Conn {
        id: "claude",
        group: Group::Sub,
        transport: Transport::Cli,
        label_key: "L_CONN_CLAUDE",
        image_input: true,
        key_target: None,
        hosts: &[],
    },
    Conn {
        id: "codex",
        group: Group::Sub,
        transport: Transport::Cli,
        label_key: "L_CONN_CODEX",
        image_input: true,
        key_target: None,
        hosts: &[],
    },
    Conn {
        id: "agy",
        group: Group::Sub,
        transport: Transport::Cli,
        label_key: "L_CONN_AGY",
        image_input: false,
        key_target: None,
        hosts: &[],
    },
    // anthropic·openai 는 단계 5 의 apiKey 방식 target 을 그대로 써서 옛 키가 이전 코드 없이 키 연결로 보인다(V-4).
    Conn {
        id: "anthropic",
        group: Group::Key,
        transport: Transport::Http,
        label_key: "L_CONN_ANTHROPIC",
        image_input: true,
        key_target: Some("popeditor:claude"),
        hosts: &["api.anthropic.com"],
    },
    Conn {
        id: "openai",
        group: Group::Key,
        transport: Transport::Http,
        label_key: "L_CONN_OPENAI",
        image_input: true,
        key_target: Some("popeditor:codex"),
        hosts: &["api.openai.com"],
    },
    Conn {
        id: "google",
        group: Group::Key,
        transport: Transport::Http,
        label_key: "L_CONN_GOOGLE",
        image_input: true,
        key_target: Some("popeditor:google"),
        hosts: &["generativelanguage.googleapis.com"],
    },
    Conn {
        id: "openrouter",
        group: Group::Free,
        transport: Transport::Http,
        label_key: "L_CONN_OPENROUTER",
        image_input: false,
        key_target: Some("popeditor:openrouter"),
        hosts: &["openrouter.ai"],
    },
];

/// 구독 우선순위 = 표의 구독 줄 순서 고정(F22 — 상태판·재시도 대상이 저장 순서 대신 씀).
pub(crate) fn sub_order() -> &'static [String] {
    static ORDER: LazyLock<Vec<String>> = LazyLock::new(|| {
        (CONNS.iter())
            .filter(|c| c.group == Group::Sub)
            .map(|c| c.id.to_owned())
            .collect()
    });
    &ORDER
}

/// 연결 문구 키 `L_CONN_<ID>`(오류 params `provider`, F14). 표에 없는 id 는 그대로.
pub(crate) fn label_key(id: &'static str) -> &'static str {
    CONNS
        .iter()
        .find(|c| c.id == id)
        .map_or(id, |c| c.label_key)
}

/// 연결 짧은 이름(`L_CONN_*` 문구). 표에 없는 id 는 그대로.
pub(crate) fn short_name(id: &'static str) -> &'static str {
    CONNS
        .iter()
        .find(|c| c.id == id)
        .map_or(id, |c| crate::error::text(c.label_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_ids_groups_transports_images() {
        let rows: Vec<_> = (CONNS.iter())
            .map(|c| (c.id, c.group, c.transport, c.image_input))
            .collect();
        let (cli, http) = (Transport::Cli, Transport::Http);
        assert_eq!(
            rows,
            [
                ("claude", Group::Sub, cli, true),
                ("codex", Group::Sub, cli, true),
                ("agy", Group::Sub, cli, false),
                ("anthropic", Group::Key, http, true),
                ("openai", Group::Key, http, true),
                ("google", Group::Key, http, true),
                ("openrouter", Group::Free, http, false),
            ]
        );
    }

    /// 구독 기본 우선순위 = 표 순서의 구독 줄(F12, 2026-12-15 사용자 확정).
    #[test]
    fn subscription_priority() {
        let subs: Vec<_> = (CONNS.iter())
            .filter(|c| c.group == Group::Sub)
            .map(|c| c.id)
            .collect();
        assert_eq!(subs, ["claude", "codex", "agy"]);
        assert_eq!(sub_order(), subs);
    }

    #[test]
    fn key_targets_reuse_old_names() {
        let targets: Vec<_> = CONNS.iter().map(|c| (c.id, c.key_target)).collect();
        assert_eq!(
            targets,
            [
                ("claude", None),
                ("codex", None),
                ("agy", None),
                ("anthropic", Some("popeditor:claude")),
                ("openai", Some("popeditor:codex")),
                ("google", Some("popeditor:google")),
                ("openrouter", Some("popeditor:openrouter")),
            ]
        );
    }

    #[test]
    fn hosts_only_for_http_and_exact_allow_list() {
        let mut all: Vec<_> = CONNS.iter().flat_map(|c| c.hosts.iter().copied()).collect();
        all.sort_unstable();
        all.dedup();
        let want = [
            "api.anthropic.com",
            "api.openai.com",
            "generativelanguage.googleapis.com",
            "openrouter.ai",
        ];
        assert_eq!(all, want);
        for c in &CONNS {
            let cli = c.transport == Transport::Cli;
            assert_eq!(c.hosts.is_empty(), cli, "{}", c.id);
        }
    }

    #[test]
    fn label_key_known_id_or_same() {
        assert_eq!(label_key("openrouter"), "L_CONN_OPENROUTER");
        assert_eq!(label_key("nope"), "nope");
    }

    #[test]
    fn label_keys_follow_id() {
        for c in &CONNS {
            assert_eq!(c.label_key, format!("L_CONN_{}", c.id.to_uppercase()));
        }
    }

    #[test]
    fn serializes_without_secrets() {
        let row = CONNS.iter().find(|c| c.id == "openrouter").unwrap();
        let v = serde_json::to_value(row).unwrap();
        let want = serde_json::json!({
            "id": "openrouter", "group": "free", "transport": "http",
            "labelKey": "L_CONN_OPENROUTER", "imageInput": false,
            "keyTarget": "popeditor:openrouter", "hosts": ["openrouter.ai"],
        });
        assert_eq!(v, want);
    }
}
