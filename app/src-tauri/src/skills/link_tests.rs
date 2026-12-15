// 링크 형식 시험(link.rs 의 `mod tests`): T15.10(형식) — 정상 꼴과 거부 사례 표.
use super::*;

fn ok(link: &str) -> (String, String, String, String) {
    let p = parse(link).expect("정상 링크");
    (p.owner, p.repo, p.branch, p.folder)
}

fn parts(owner: &str, repo: &str, branch: &str, folder: &str) -> (String, String, String, String) {
    (
        owner.to_owned(),
        repo.to_owned(),
        branch.to_owned(),
        folder.to_owned(),
    )
}

#[test]
fn one_segment_folder() {
    assert_eq!(
        ok("https://github.com/acme/skills/tree/main/brand-tone"),
        parts("acme", "skills", "main", "brand-tone")
    );
}

#[test]
fn nested_folder_joined_with_slash() {
    assert_eq!(
        ok("https://github.com/a.b/r_1/tree/v1.2/skills/x/brand-tone"),
        parts("a.b", "r_1", "v1.2", "skills/x/brand-tone")
    );
}

#[test]
fn one_trailing_slash_allowed() {
    assert_eq!(
        ok("https://github.com/acme/skills/tree/main/brand-tone/"),
        parts("acme", "skills", "main", "brand-tone")
    );
}

#[test]
fn surrounding_whitespace_trimmed_and_host_case_ignored() {
    assert_eq!(
        ok("  \tHTTPS://GitHub.COM/acme/skills/tree/main/s\n"),
        parts("acme", "skills", "main", "s")
    );
}

#[test]
fn slash_in_branch_takes_first_segment_only() {
    assert_eq!(
        ok("https://github.com/acme/skills/tree/feature/x/brand-tone"),
        parts("acme", "skills", "feature", "x/brand-tone")
    );
}

#[test]
fn length_limit_from_limits() {
    let max = limits::get().link_url_max_bytes;
    assert_eq!(max, 4096);
    let head = "https://github.com/o/r/tree/main/";
    let at_max = format!("{head}{}", "a".repeat(max - head.len()));
    assert!(parse(&at_max).is_ok());
    assert!(parse(&format!(" {at_max} ")).is_ok());
    let over = format!("{at_max}a");
    assert_eq!(parse(&over), Err(AppError::new(ErrorCode::SkillLink, &[])));
}

#[test]
fn rejected_links_table() {
    let cases = [
        "",
        "   ",
        "github.com/o/r/tree/main/s",
        "//github.com/o/r/tree/main/s",
        "http://github.com/o/r/tree/main/s",
        "ftp://github.com/o/r/tree/main/s",
        "https://www.github.com/o/r/tree/main/s",
        "https://gist.github.com/o/r/tree/main/s",
        "https://api.github.com/repos/o/r/contents/s",
        "https://github.com.evil.com/o/r/tree/main/s",
        "https://github.com:443/o/r/tree/main/s",
        "https://user@github.com/o/r/tree/main/s",
        "https://github.com@evil.com/o/r/tree/main/s",
        "https://github.com/o/r",
        "https://github.com/o/r/",
        "https://github.com/o/r/tree/main",
        "https://github.com/o/r/tree/main/",
        "https://github.com/o/r/blob/main/s/SKILL.md",
        "https://github.com/o/r/TREE/main/s",
        "https://github.com/o/r/tree/main/s/../x",
        "https://github.com/o/r/tree/main/./s",
        "https://github.com/../r/tree/main/s",
        "https://github.com/o/r/tree/../s",
        "https://github.com/o/r/tree/main/s%2Fx",
        "https://github.com/o/r/tree/main/s?x=1",
        "https://github.com/o/r/tree/main/s#readme",
        "https://github.com/o//r/tree/main/s",
        "https://github.com/o/r/tree/main/s//",
        "https://github.com//o/r/tree/main/s",
        "https://github.com/o/r/tree/main/s x",
        "https://github.com/o/r/tree/main/s\\x",
        "https://github.com/o/r/tree/main/s\n/x",
        "https://github.com/o/r/tree/main/스킬",
        "https://github.com/o/r/tree/main/s:x",
    ];
    let bad = AppError::new(ErrorCode::SkillLink, &[]);
    for link in cases {
        assert_eq!(parse(link), Err(bad.clone()), "{link:?}");
    }
}
