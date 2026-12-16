// ai catalog: 연결별 앱 고정 모델 목록(catalog.json, 빌드에 포함 — design/connect.md V-9). 모델 갱신 = 데이터 파일 한 곳.
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::conn::CONNS;
use super::model::Effort;

/// 고정 모델 한 줄. `short` = 앱 고정 이름표(Opus·Sonnet…), `efforts` 가 비면 강도 지원 안 함.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelEntry {
    pub id: &'static str,
    pub short: &'static str,
    pub efforts: Vec<Effort>,
}

type Table = BTreeMap<&'static str, Vec<ModelEntry>>;

// 빌드에 포함된 데이터라 첫 사용 때 한 번만 검사한다. 위반은 테스트(shipped_catalog_is_valid)가 먼저 잡는다.
static TABLE: LazyLock<Table> = LazyLock::new(|| {
    parse(include_str!("catalog.json")).unwrap_or_else(|e| panic!("catalog.json: {e}"))
});

/// 그 연결의 고정 목록(표 순서). 모르는 연결은 빈 목록.
pub(crate) fn models(conn: &str) -> &'static [ModelEntry] {
    TABLE.get(conn).map_or(&[], Vec::as_slice)
}

/// 모델 ID 문자 규칙(F12 무결성): 1~128자, `[A-Za-z0-9._:/-]` 만.
pub(crate) fn valid_id(id: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._:/-".contains(c);
    (1..=128).contains(&id.len()) && id.chars().all(allowed)
}

fn parse(src: &'static str) -> Result<Table, String> {
    let table: Table = serde_json::from_str(src).map_err(|e| e.to_string())?;
    let conns: BTreeSet<_> = CONNS.iter().map(|c| c.id).collect();
    if !table.keys().eq(conns.iter()) {
        return Err(format!("conn keys {:?} != {conns:?}", table.keys()));
    }
    for (conn, list) in &table {
        let (mut ids, mut shorts) = (HashSet::new(), HashSet::new());
        for m in list {
            if !valid_id(m.id) {
                return Err(format!("{conn}: bad id {:?}", m.id));
            }
            if m.short.trim().is_empty() {
                return Err(format!("{conn}: empty short for {}", m.id));
            }
            if !ids.insert(m.id) || !shorts.insert(m.short) {
                return Err(format!("{conn}: duplicate {} / {}", m.id, m.short));
            }
        }
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_catalog_is_valid() {
        let table = parse(include_str!("catalog.json")).expect("valid");
        assert_eq!(table.len(), CONNS.len());
        for c in &CONNS {
            assert!(models(c.id).iter().all(|m| valid_id(m.id)), "{}", c.id);
        }
    }

    /// CLI 구독은 F2 그대로: claude 4개·codex 예비 3개(Luna·Astra·6.3 Astra 순)·강도 5단계, agy 는 빈 목록.
    #[test]
    fn cli_lists_match_f2() {
        let ids: Vec<_> = models("claude").iter().map(|m| (m.id, m.short)).collect();
        let want = [
            ("claude-opus-5-5", "Opus"),
            ("claude-sonnet-5-5", "Sonnet"),
            ("claude-haiku-5-5", "Haiku"),
            ("claude-fable-5-2", "Fable"),
        ];
        assert_eq!(ids, want);
        let codex: Vec<_> = models("codex").iter().map(|m| (m.id, m.short)).collect();
        let want = [
            ("gpt-6-luna", "Luna"),
            ("gpt-6.2-astra", "Astra"),
            ("gpt-6.3-astra", "6.3 Astra"),
        ];
        assert_eq!(codex, want);
        let five = |id| models(id).iter().all(|m| m.efforts.len() == 5);
        assert!(five("claude") && five("codex"));
        assert!(models("agy").is_empty());
        assert!(models("auto").is_empty());
        assert!(models("openrouter").iter().all(|m| m.id.ends_with(":free")));
    }

    #[test]
    fn id_rule_edges() {
        assert!(valid_id("a") && valid_id(&"a".repeat(128)));
        assert!(valid_id("google/gemma-4-31b-it:free") && valid_id("gpt-6.2-sol"));
        let long = "a".repeat(129);
        for bad in ["", &long, "a b", "-p\n", "모델", "a;b", "~x", "a\\b"] {
            assert!(!valid_id(bad), "{bad:?}");
        }
    }

    fn one(conn_models: &str) -> String {
        let empty: Vec<_> = (CONNS.iter())
            .filter(|c| c.id != "claude")
            .map(|c| format!("\"{}\": []", c.id))
            .collect();
        format!("{{\"claude\": [{conn_models}], {}}}", empty.join(", "))
    }

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    #[test]
    fn rejects_bad_rows() {
        let row = |id: &str, s: &str| format!(r#"{{"id":"{id}","short":"{s}","efforts":[]}}"#);
        let ok = one(&[row("a", "A"), row("b", "B")].join(","));
        assert!(parse(leak(ok)).is_ok());
        let bad = [
            one(&[row("a", "A"), row("a", "B")].join(",")),
            one(&[row("a", "A"), row("b", "A")].join(",")),
            one(&row("a b", "A")),
            one(&row(&"a".repeat(129), "A")),
            one(&row("", "A")),
            one(&row("a", " ")),
            one(r#"{"id":"a","short":"A","efforts":["ultra"]}"#),
            one(r#"{"id":"a","short":"A","efforts":[],"extra":1}"#),
            r#"{"claude": []}"#.to_owned(),
            one("").replace("{\"claude\"", "{\"unknown\": [], \"claude\""),
        ];
        for src in bad {
            assert!(parse(leak(src.clone())).is_err(), "{src}");
        }
    }
}
