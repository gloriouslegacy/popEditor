// redact: 로그·화면 문장 속 API 키 가림 함수와 키 등록부(baseline D6, 명세 Q4·F2). 아무것도 import 하지 않는다.

/// 가린 뒤에도 보여 주는 끝 글자 수.
const KEEP: usize = 4;
/// 원문을 모르는 키를 알아보는 접두(`sk-ant-…` 는 `sk-` 에 포함된다).
const KEY_PREFIXES: [&str; 2] = ["sk-", "AIza"];
/// 접두로 찾은 토큰이 키로 취급되는 최소 길이(`sk-abc` 같은 짧은 낱말 오탐 방지).
const MIN_PATTERN_LEN: usize = 20;

/// 앱이 띄우는 자식(AI CLI·PDF 그리기)에 상속하지 않는 AI 키·토큰·엔드포인트·백엔드 전환 env 단일 원천
/// (ai-cli.md 지우는 env 목록). 표에 없거나 [모름]인 제공자 키까지 막아 다른 과금·엔드포인트로 새지 않게 한다.
/// 계정 로그인 수단 `CLAUDE_CODE_OAUTH_TOKEN` 은 넣지 않는다. Windows 는 std `Command` 의 env 이름 비교가
/// 대소문자를 무시하므로 OS 분기가 필요 없다.
pub(crate) const SECRET_ENVS: [&str; 17] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_PROFILE",
    "ANTHROPIC_BEDROCK_BASE_URL",
    "ANTHROPIC_VERTEX_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "OPENAI_BASE_URL",
    "CODEX_API_KEY",
    "CODEX_ACCESS_TOKEN",
    "GOOGLE_GENAI_USE_VERTEXAI",
];

/// 끝 4자리 외에는 `*` 로 바꾼다. 4자 이하면 전부 가린다(끝 4자리 = 원문 전체가 되므로).
pub(crate) fn mask(secret: &str) -> String {
    let n = secret.chars().count();
    if n <= KEEP {
        return "*".repeat(n);
    }
    let tail: String = secret.chars().skip(n - KEEP).collect();
    format!("{}{tail}", "*".repeat(n - KEEP))
}

/// 등록된 키 원문(프로세스 전역). 로그 포맷터가 줄마다 읽는다.
static REGISTRY: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// 키 원문을 등록부에 올린다. 빈 값은 무시하고, 길이 하한은 두지 않는다(알려진 키는 짧아도 가린다, 4자 이하는 전부).
/// 락이 오염돼도 계속 쓴다: 가림이 멈추는 것보다 낫다.
pub(crate) fn register_secret(secret: &str) {
    if secret.is_empty() {
        return;
    }
    let mut reg = REGISTRY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !reg.iter().any(|s| s == secret) {
        reg.push(secret.to_owned());
    }
}

/// 키 원문을 등록부에서 뺀다(키 삭제·교체 때).
pub(crate) fn unregister_secret(secret: &str) {
    REGISTRY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .retain(|s| s != secret);
}

/// 등록된 키 원문과 흔한 키 접두 패턴을 모두 가린다.
pub(crate) fn redact_registered(text: &str) -> String {
    let reg = REGISTRY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let secrets: Vec<&str> = reg.iter().map(String::as_str).collect();
    redact(text, &secrets)
}

/// 알려진 키 원문(`secrets`)과 흔한 키 접두 패턴을 모두 가린다.
pub(crate) fn redact(text: &str, secrets: &[&str]) -> String {
    redact_patterns(&redact_known(text, secrets))
}

/// 알려진 키 원문이 나오는 곳을 모두 가린다. 빈 값은 건너뛴다.
/// 원문에서 모든 일치 구간(서로·자기 자신과 겹치는 것 포함)을 먼저 모아 겹치는 구간을 합친 뒤 한 번에 가린다.
/// 합친 구간은 하나의 값으로 보고 그 끝 4자리만 남긴다(각 키의 끝 4자리를 따로 남기면 겹친 키의 앞부분이 샌다).
/// 맞닿기만 한 구간은 합치지 않는다(각 키에 끝 4자리 규칙을 그대로 적용).
fn redact_known(text: &str, secrets: &[&str]) -> String {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for s in secrets.iter().filter(|s| !s.is_empty()) {
        let mut from = 0;
        while let Some(i) = text[from..].find(s) {
            let start = from + i;
            spans.push((start, start + s.len()));
            from = start + s.chars().next().map_or(1, char::len_utf8);
        }
    }
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in spans {
        match merged.last_mut() {
            Some(last) if start < last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (start, end) in merged {
        out.push_str(&text[done..start]);
        out.push_str(&mask(&text[start..end]));
        done = end;
    }
    out.push_str(&text[done..]);
    out
}

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// 접두 앞 글자 경계: 처음이거나 영숫자·`-` 가 아니면 키의 시작으로 본다.
/// `_`·`=`·`:`·공백 뒤(`API_KEY_sk-…`, `k=sk-…`)는 가리고, `task-sk-…`·`desk-…`·`xAIza…` 같은 낱말 안쪽은 둔다.
fn starts_key(prev: Option<char>) -> bool {
    !prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 경계(`starts_key`)에서 시작하는 `sk-…`·`AIza…` 토큰(영숫자·`-`·`_`)을 가린다.
fn redact_patterns(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut prev: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        if starts_key(prev) && KEY_PREFIXES.iter().any(|p| rest.starts_with(p)) {
            let end = rest.find(|ch| !is_key_char(ch)).unwrap_or(rest.len());
            if end >= MIN_PATTERN_LEN {
                out.push_str(&mask(&rest[..end]));
                prev = rest[..end].chars().last();
                rest = &rest[end..];
                continue;
            }
        }
        out.push(c);
        prev = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "my-secret-key-123456";
    const MASKED: &str = "****************3456";

    #[test]
    fn mask_keeps_last_four() {
        assert_eq!(mask(KEY), MASKED);
        assert_eq!(mask("abcde"), "*bcde");
    }

    #[test]
    fn mask_hides_keys_of_four_chars_or_less() {
        assert_eq!(mask("abcd"), "****");
        assert_eq!(mask("ab"), "**");
        assert_eq!(mask(""), "");
    }

    #[test]
    fn known_key_in_middle_end_and_repeated() {
        let middle = format!("call {KEY} done");
        assert_eq!(redact_known(&middle, &[KEY]), format!("call {MASKED} done"));
        let end = format!("key={KEY}");
        assert_eq!(redact_known(&end, &[KEY]), format!("key={MASKED}"));
        let twice = format!("{KEY} {KEY}");
        assert_eq!(redact_known(&twice, &[KEY]), format!("{MASKED} {MASKED}"));
        assert!(!redact_known(&twice, &[KEY]).contains(KEY));
    }

    #[test]
    fn known_short_key_fully_masked() {
        assert_eq!(redact_known("pin=ab12;", &["ab12"]), "pin=****;");
    }

    #[test]
    fn known_empty_inputs() {
        assert_eq!(redact_known("", &[KEY]), "");
        assert_eq!(redact_known("no keys here", &[""]), "no keys here");
        assert_eq!(redact_known("no keys here", &[]), "no keys here");
        assert_eq!(redact("", &[]), "");
    }

    #[test]
    fn known_longer_key_wins_over_its_prefix() {
        let long = "abcdefgh12345678";
        let out = redact_known(&format!("x {long} y"), &["abcdefgh", long]);
        assert_eq!(out, format!("x {} y", mask(long)));
    }

    #[test]
    fn known_overlapping_secrets_masked_as_one_span() {
        let (a, b) = ("abcdef123456", "123456xyz");
        let out = redact_known("x abcdef123456xyz y", &[a, b]);
        assert_eq!(out, format!("x {} y", mask("abcdef123456xyz")));
        let (c, d) = ("abcd1234", "1234wxyz5678");
        let out = redact_known("abcd1234wxyz5678", &[c, d]);
        assert_eq!(out, mask("abcd1234wxyz5678"));
    }

    #[test]
    fn non_ascii_sentence_and_key() {
        let out = redact_known(&format!("키 {KEY} 로 호출 실패, 다시 시도"), &[KEY]);
        assert_eq!(out, format!("키 {MASKED} 로 호출 실패, 다시 시도"));
        let hangul = "비밀번호한글키값";
        let out = redact_known(&format!("{hangul} 끝"), &[hangul]);
        assert_eq!(out, "****한글키값 끝");
    }

    #[test]
    fn patterns_mask_common_prefixes() {
        let openai = "sk-proj-AbCdEfGhIjKlMnOpQrSt1234";
        let anthropic = "sk-ant-api03-AbCdEfGhIjKlMnOp-xyz9";
        let google = "AIzaSyAbCdEfGhIjKlMnOpQrStUvWx12";
        let out = redact_patterns(&format!("오류: {openai}, {anthropic} 그리고 {google}"));
        let (a, b, c) = (mask(openai), mask(anthropic), mask(google));
        assert_eq!(out, format!("오류: {a}, {b} 그리고 {c}"));
        assert!(out.ends_with("Wx12"));
    }

    #[test]
    fn patterns_ignore_short_tokens_and_inner_matches() {
        assert_eq!(redact_patterns("sk-abc"), "sk-abc");
        let inner = "task-sk-aaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(redact_patterns(inner), inner);
        assert_eq!(redact_patterns("한글만 있는 문장"), "한글만 있는 문장");
        let glued = "desk-aaaaaaaaaaaaaaaaaaaaaaaa xAIzaSyAbCdEfGhIjKlMnOpQrSt";
        assert_eq!(redact_patterns(glued), glued);
    }

    #[test]
    fn patterns_mask_keys_after_underscore_equals_colon() {
        let key = "sk-ant-api03-AbCdEfGhIjKlMnOp";
        let google = "AIzaSyAbCdEfGhIjKlMnOpQrSt";
        let out = redact_patterns(&format!("API_KEY_{key} k={key} t:{google} G_{google}"));
        let (m, g) = (mask(key), mask(google));
        assert_eq!(out, format!("API_KEY_{m} k={m} t:{g} G_{g}"));
    }

    #[test]
    fn redact_combines_known_and_patterns() {
        let pat = "sk-ant-api03-AbCdEfGhIjKlMnOp";
        let out = redact(&format!("{KEY} / {pat}"), &[KEY]);
        assert_eq!(out, format!("{MASKED} / {}", mask(pat)));
    }
}
