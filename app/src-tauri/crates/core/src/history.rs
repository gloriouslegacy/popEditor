//! 대화 기록(chat.json)·되돌리기(undo.json) 저장 형식과 순수 규칙 — design-format.md F7-1·F7-2.
//! 파일 읽기 바이트 상한·`.bad` 이동·시각(`at`)·`provider` 길이 검사는 projects 몫.

use serde::{Deserialize, Serialize};

use crate::limits;
use crate::migrate::{Format, Step};
use crate::validate::{Invalid, InvalidKind};
use crate::{Design, Preset};

/// 항목 1개 = 화면 2줄(사용자 문장 + AI 결과).
const LINES_PER_ENTRY: usize = 2;
const ELLIPSIS: char = '…';

/// `projects/<id>/chat.json` — 배열 순서 = 시간 순.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChatFile {
    /// 형식 버전(F6). 새 `result` 종류를 더하면 올린다.
    pub v: u32,
    pub entries: Vec<ChatEntry>,
}

impl Format for ChatFile {
    const STEPS: &'static [Step] = &[];
}

/// 주고받기 1회. 합친 표시 문자열은 저장하지 않는다(화면이 messages 문구로 만든다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChatEntry {
    /// RFC3339 로컬 오프셋 — projects 명령이 붙인다.
    pub at: String,
    pub user: String,
    pub provider: ChatProvider,
    #[serde(flatten)]
    pub result: ChatResult,
}

/// 기록 때의 제공자 ID·표시 이름(목록이 바뀌어도 옛 이름이 남는다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChatProvider {
    pub id: String,
    pub name: String,
}

/// `result` 태그. 취소는 `Failed` + `code:"E_CANCELLED"`, 덮어쓰기 "아니오"는 `NotApplied`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum ChatResult {
    Ok { summary: String },
    Failed { code: String, message: String },
    NotApplied,
}

/// `projects/<id>/undo.json` — 마지막 AI 수정 적용 직전 시안 1개. Design `v` 가 오르면 함께 올린다.
#[derive(Debug, Serialize, Deserialize)]
pub struct UndoFile {
    pub v: u32,
    /// RFC3339 로컬 오프셋.
    pub at: String,
    pub design: Design,
}

impl Format for UndoFile {
    const STEPS: &'static [Step] = &[];
}

/// 맨 뒤에 붙이고, 줄 수(항목 × 2)가 `max_lines` 를 넘으면 앞(오래된 것)부터 항목째 버린다. 버린 항목 수를 돌려준다.
pub fn push_entry(entries: &mut Vec<ChatEntry>, entry: ChatEntry, max_lines: usize) -> usize {
    entries.push(entry);
    let dropped = entries.len().saturating_sub(max_lines / LINES_PER_ENTRY);
    entries.drain(..dropped);
    dropped
}

/// 저장 전 정리: `user` 앞뒤 공백 제거, `summary`·`message` 가 `chatReplyMaxChars` 글자(코드 포인트)를
/// 넘으면 앞부분 + `…` 로 그 글자 수에 맞춘다.
pub fn normalize_chat_entry(e: &mut ChatEntry) {
    e.user = e.user.trim().to_string();
    let max = limits::get().chat_reply_max_chars;
    match &mut e.result {
        ChatResult::Ok { summary } => clip(summary, max),
        ChatResult::Failed { message, .. } => clip(message, max),
        ChatResult::NotApplied => {}
    }
}

fn clip(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s
            .chars()
            .take(max.saturating_sub(1))
            .chain([ELLIPSIS])
            .collect();
    }
}

/// 저장 때 검사: `user` 앞뒤 공백을 뺀 1~`editMessageMaxChars` 글자(아니면 `Range`),
/// `failed` 의 `code` = `E_` + 대문자·`_`(아니면 `Format`). 실패하면 그 항목만 쓰지 않는다.
pub fn validate_chat_entry(e: &ChatEntry) -> Vec<Invalid> {
    let n = e.user.trim().chars().count();
    let mut out = Vec::new();
    if !(1..=limits::get().edit_message_max_chars).contains(&n) {
        out.push(Invalid {
            field: "user",
            kind: InvalidKind::Range,
        });
    }
    if let ChatResult::Failed { code, .. } = &e.result {
        if !is_error_code(code) {
            out.push(Invalid {
                field: "code",
                kind: InvalidKind::Format,
            });
        }
    }
    out
}

fn is_error_code(s: &str) -> bool {
    s.strip_prefix("E_").is_some_and(|rest| {
        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
    })
}

/// 되돌리기 시안의 canvas 크기가 프로젝트 프리셋과 다른지(F7-2 ④ — 다르면 되돌리기 "없음", 로그 reason=canvas).
pub fn undo_canvas_differs(undo: &UndoFile, preset: &Preset) -> bool {
    (undo.design.canvas.w, undo.design.canvas.h) != (preset.w, preset.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::{read, MigrateError};
    use serde_json::Value;

    const CHAT: &str = include_str!("../../../../shared/fixtures/chat/v1/basic.json");
    const UNDO: &str = include_str!("../../../../shared/fixtures/undo/v1/basic.json");
    const PROJECT: &str = include_str!("../../../../shared/fixtures/project/v1/basic.json");

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    fn chat() -> ChatFile {
        read::<ChatFile>(json(CHAT)).unwrap().value
    }

    fn entry(user: &str, result: ChatResult) -> ChatEntry {
        ChatEntry {
            at: "2026-12-09T22:10:03+09:00".into(),
            user: user.into(),
            provider: ChatProvider {
                id: "claude".into(),
                name: "Claude".into(),
            },
            result,
        }
    }

    fn ok(user: &str) -> ChatEntry {
        entry(
            user,
            ChatResult::Ok {
                summary: "변경 없음".into(),
            },
        )
    }

    #[test]
    fn fixtures_round_trip_as_current_format() {
        let c = read::<ChatFile>(json(CHAT)).unwrap();
        assert_eq!(c.migrated_from, None);
        assert_eq!(serde_json::to_value(&c.value).unwrap(), json(CHAT));
        let u = read::<UndoFile>(json(UNDO)).unwrap();
        assert_eq!(u.migrated_from, None);
        assert_eq!(serde_json::to_value(&u.value).unwrap(), json(UNDO));
    }

    fn rejects_newer_and_missing_v<T: Format>(src: &str) {
        let mut newer = json(src);
        newer["v"] = Value::from(2);
        let newer = read::<T>(newer).err();
        assert!(matches!(newer, Some(MigrateError::Newer { v: 2 })));
        let mut missing = json(src);
        missing.as_object_mut().unwrap().remove("v");
        let missing = read::<T>(missing).err();
        assert!(matches!(missing, Some(MigrateError::BadVersion)));
    }

    #[test]
    fn newer_v_is_rejected_and_missing_v_is_bad_version() {
        rejects_newer_and_missing_v::<ChatFile>(CHAT);
        rejects_newer_and_missing_v::<UndoFile>(UNDO);
    }

    #[test]
    fn three_result_kinds_round_trip() {
        let results: Vec<ChatResult> = chat().entries.into_iter().map(|e| e.result).collect();
        let failed = |code: &str, message: &str| ChatResult::Failed {
            code: code.into(),
            message: message.into(),
        };
        assert_eq!(
            results,
            [
                ChatResult::Ok {
                    summary: "제목 72→96px, 가격 색 #E60012".into()
                },
                failed("E_TIMEOUT", "Codex 응답이 180초 안에 오지 않았습니다"),
                failed("E_CANCELLED", "취소했습니다"),
                ChatResult::NotApplied,
            ]
        );
        for r in results {
            let e = entry("가격 더 크게", r);
            let back: ChatEntry =
                serde_json::from_value(serde_json::to_value(&e).unwrap()).unwrap();
            assert_eq!(back, e);
        }
        let not_applied = serde_json::to_value(entry("a", ChatResult::NotApplied)).unwrap();
        let keys: Vec<&String> = not_applied.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["at", "provider", "result", "user"]);
        assert_eq!(not_applied["result"], "notApplied");
    }

    #[test]
    fn unknown_result_kind_is_invalid() {
        let mut v = json(CHAT);
        v["entries"][0]["result"] = Value::from("cancelled");
        assert!(matches!(read::<ChatFile>(v), Err(MigrateError::Invalid(_))));
    }

    #[test]
    fn push_entry_drops_oldest_whole_entries_over_line_limit() {
        let max_lines = limits::get().chat_lines_max;
        let full = max_lines / LINES_PER_ENTRY;
        let mut entries: Vec<ChatEntry> = (0..full).map(|i| ok(&i.to_string())).collect();
        assert_eq!(push_entry(&mut entries, ok("new"), max_lines), 1);
        assert_eq!(entries.len() * LINES_PER_ENTRY, max_lines);
        assert_eq!(
            (entries[0].user.as_str(), entries[full - 1].user.as_str()),
            ("1", "new")
        );

        let mut small = vec![ok("a"), ok("b")];
        assert_eq!(push_entry(&mut small, ok("c"), max_lines), 0);
        assert_eq!(small.len(), 3);
        // 홀수 상한: 짝이 갈라지지 않게 항목째로만 남긴다.
        assert_eq!(push_entry(&mut small, ok("d"), 5), 2);
        let users: Vec<&str> = small.iter().map(|e| e.user.as_str()).collect();
        assert_eq!(users, ["c", "d"]);
    }

    #[test]
    fn user_must_be_one_to_max_chars_after_trim() {
        let max = limits::get().edit_message_max_chars;
        let range = vec![Invalid {
            field: "user",
            kind: InvalidKind::Range,
        }];
        // 한글·이모지 모두 코드 포인트 1글자로 센다.
        let at_max = "가".repeat(max - 1) + "😀";
        for (user, want) in [
            ("", range.clone()),
            ("   ", range.clone()),
            ("a", vec![]),
            (&at_max, vec![]),
            (&format!(" {at_max} "), vec![]),
            (&(at_max.clone() + "가"), range.clone()),
        ] {
            assert_eq!(
                validate_chat_entry(&ok(user)),
                want,
                "{}",
                user.chars().count()
            );
        }
        let mut e = ok("  가격 더 크게 ");
        normalize_chat_entry(&mut e);
        assert_eq!(e.user, "가격 더 크게");
    }

    #[test]
    fn failed_code_must_be_e_upper_underscore() {
        let failed = |code: &str| {
            let r = ChatResult::Failed {
                code: code.into(),
                message: "m".into(),
            };
            validate_chat_entry(&entry("a", r))
        };
        for good in ["E_TIMEOUT", "E_CANCELLED", "E_BAD_RESPONSE"] {
            assert_eq!(failed(good), vec![], "{good}");
        }
        for bad in [
            "",
            "E_",
            "TIMEOUT",
            "e_timeout",
            "E_timeout",
            "E_TIME1",
            "E_TIME OUT",
            "XE_A",
        ] {
            let want = vec![Invalid {
                field: "code",
                kind: InvalidKind::Format,
            }];
            assert_eq!(failed(bad), want, "{bad}");
        }
    }

    #[test]
    fn reply_over_max_chars_is_clipped_by_code_points() {
        let max = limits::get().chat_reply_max_chars;
        let at_max = "😀".repeat(max);
        let over = "가".repeat(max + 3);
        let clipped = "가".repeat(max - 1) + "…";
        let cases = [(at_max.clone(), at_max), (over.clone(), clipped.clone())];
        for (src, want) in cases {
            let mut e = entry(
                "a",
                ChatResult::Ok {
                    summary: src.clone(),
                },
            );
            normalize_chat_entry(&mut e);
            assert_eq!(
                e.result,
                ChatResult::Ok {
                    summary: want.clone()
                }
            );

            let mut e = entry(
                "a",
                ChatResult::Failed {
                    code: "E_CLI".into(),
                    message: src,
                },
            );
            normalize_chat_entry(&mut e);
            let ChatResult::Failed { message, .. } = &e.result else {
                unreachable!()
            };
            assert_eq!(message, &want);
            assert_eq!(message.chars().count(), max);
        }
    }

    #[test]
    fn undo_canvas_mismatch_is_detected() {
        let preset: Preset = serde_json::from_value(json(PROJECT)["preset"].clone()).unwrap();
        let mut undo = read::<UndoFile>(json(UNDO)).unwrap().value;
        assert!(!undo_canvas_differs(&undo, &preset));
        undo.design.canvas.w = preset.w + 1;
        assert!(undo_canvas_differs(&undo, &preset));
        undo.design.canvas.w = preset.w;
        undo.design.canvas.h = preset.h - 1;
        assert!(undo_canvas_differs(&undo, &preset));
    }
}
