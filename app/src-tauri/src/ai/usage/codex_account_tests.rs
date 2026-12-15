// Codex 계정 지문 테스트(codex_tests.rs 의 하위 모듈): T13.8 토큰 파일의 계정이 바뀌면 캐시가 앞 값을 버리게 한다.
use super::*;

const SWITCHED: &str = "codex-usage-switched-account-31ef";

fn auth_of(account: &str) -> Vec<u8> {
    let mut file = auth();
    file["tokens"]["account_id"] = json!(account);
    file.to_string().into_bytes()
}

/// 요청 결과를 `answer` 로 정한 조회의 계정 지문과 결과.
fn account(
    file: &[u8],
    config: Option<&str>,
    answer: Result<Vec<u8>, UsageFail>,
) -> (Option<u64>, Result<CodexUsage, Failure>) {
    let dir = home(file, config);
    super::super::fetch_with(dir.path(), |_| answer)
}

#[test]
fn t13_8_a_read_gives_the_account_print() {
    let (print, got) = account(&auth_of(ACCOUNT), None, Ok(reply()));
    assert!(print.is_some() && matches!(got, Ok(CodexUsage::Read { .. })));
}

#[test]
fn t13_8_same_account_same_print_and_switched_account_another() {
    let print = |id| account(&auth_of(id), None, Ok(reply())).0;
    assert_eq!(print(ACCOUNT), print(ACCOUNT));
    assert_ne!(print(ACCOUNT), print(SWITCHED));
}

/// 계정을 바꾼 직후 첫 조회가 실패해도 앞 계정의 값이 남지 않게 지문을 낸다.
#[test]
fn t13_8_failed_reads_still_give_the_print() {
    let want = account(&auth_of(SWITCHED), None, Ok(reply())).0;
    let cases = [
        (None, Err(UsageFail::Refused), Err(Failure::Unauthorized)),
        (None, Err(UsageFail::Timeout), Err(Failure::Timeout)),
        (None, Ok(b"not json".to_vec()), Err(Failure::Unreadable)),
        (
            Some("profile = \"work\""),
            Ok(reply()),
            Ok(CodexUsage::NeedsAppServer),
        ),
        (
            Some("model = "),
            Ok(reply()),
            Ok(CodexUsage::NeedsAppServer),
        ),
    ];
    for (config, answer, result) in cases {
        let got = account(&auth_of(SWITCHED), config, answer);
        assert_eq!(got, (want, result), "{config:?}");
    }
}

#[test]
fn t13_8_no_print_without_a_readable_account_id() {
    let no_id = json!({ "tokens": { "access_token": TOKEN } }).to_string();
    let api_key = json!({ "OPENAI_API_KEY": "sk-test" }).to_string();
    for file in [b"{ broken".as_slice(), no_id.as_bytes(), api_key.as_bytes()] {
        assert_eq!(account(file, None, Ok(reply())).0, None);
    }
    let missing = WorkDir::create().expect("temp dir");
    let got = super::super::fetch_with(missing.path(), |_| Ok(reply()));
    assert_eq!(got, (None, Ok(CodexUsage::NeedsAppServer)));
}

#[test]
fn t13_11_print_does_not_hold_the_account_id() {
    let (print, _) = account(&auth_of(ACCOUNT), None, Ok(reply()));
    let print = print.expect("print");
    for shown in [format!("{print}"), format!("{print:x}")] {
        assert!(!shown.contains(ACCOUNT), "{shown}");
    }
    assert!(released());
}
