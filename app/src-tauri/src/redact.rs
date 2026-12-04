// redact: 로그·화면 문장 속 API 키 가림 순수 함수(baseline D6, 명세 Q4). 아무것도 import 하지 않는다.

/// 가린 뒤에도 보여 주는 끝 글자 수.
const KEEP: usize = 4;
/// 원문을 모르는 키를 알아보는 접두(`sk-ant-…` 는 `sk-` 에 포함된다).
const KEY_PREFIXES: [&str; 2] = ["sk-", "AIza"];
/// 접두로 찾은 토큰이 키로 취급되는 최소 길이(`sk-abc` 같은 짧은 낱말 오탐 방지).
const MIN_PATTERN_LEN: usize = 20;

/// 끝 4자리 외에는 `*` 로 바꾼다. 4자 이하면 전부 가린다(끝 4자리 = 원문 전체가 되므로).
pub(crate) fn mask(secret: &str) -> String {
    let n = secret.chars().count();
    if n <= KEEP {
        return "*".repeat(n);
    }
    let tail: String = secret.chars().skip(n - KEEP).collect();
    format!("{}{tail}", "*".repeat(n - KEEP))
}

/// 알려진 키 원문(`secrets`)과 흔한 키 접두 패턴을 모두 가린다.
pub(crate) fn redact(text: &str, secrets: &[&str]) -> String {
    redact_patterns(&redact_known(text, secrets))
}

/// 알려진 키 원문이 나오는 곳을 모두 가린다. 빈 값은 건너뛰고, 긴 키부터 바꿔 부분 일치로 앞부분이 새지 않게 한다.
fn redact_known(text: &str, secrets: &[&str]) -> String {
    let mut sorted: Vec<&str> = secrets.iter().copied().filter(|s| !s.is_empty()).collect();
    sorted.sort_by_key(|s| std::cmp::Reverse(s.len()));
    sorted
        .into_iter()
        .fold(text.to_owned(), |acc, s| acc.replace(s, &mask(s)))
}

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// 낱말 경계에서 시작하는 `sk-…`·`AIza…` 토큰(영숫자·`-`·`_`)을 가린다.
fn redact_patterns(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut prev: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        if !prev.is_some_and(is_key_char) && KEY_PREFIXES.iter().any(|p| rest.starts_with(p)) {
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
    }

    #[test]
    fn redact_combines_known_and_patterns() {
        let pat = "sk-ant-api03-AbCdEfGhIjKlMnOp";
        let out = redact(&format!("{KEY} / {pat}"), &[KEY]);
        assert_eq!(out, format!("{MASKED} / {}", mask(pat)));
    }
}
