// ai 탐색: 명령 이름으로 CLI 실행 파일 찾기(PATH 다음 알려진 폴더, f2-ai-structure §1 discover).
use crate::platform;
use std::ffi::OsStr;
use std::path::PathBuf;

/// 실제 호출용: 현재 PATH 다음 `platform::known_bin_dirs()`.
pub(crate) fn locate(cmd: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH");
    find(cmd, path_var.as_deref(), &platform::known_bin_dirs())
}

/// PATH 항목 순서 → `extra_dirs` 순서로, 각 폴더에서 `platform::exe_names(cmd)` 순으로 첫 파일을 찾는다.
/// 상대 경로·빈 항목은 건너뛴다(작업 폴더의 같은 이름 파일을 실행하지 않게).
/// `cmd` 에 경로 구분자(`/`·`\`)나 `..` 가 있으면 None(폴더 밖 파일을 가리키지 않게).
// shortcut: 파일 여부만 보고 Unix 실행 권한은 보지 않는다(OS 분기는 platform 만),
// 권한 없는 같은 이름 파일이 앞 폴더에 있어 실행 실패가 보고되면 platform 에 실행 가능 검사를 더한다.
pub(crate) fn find(cmd: &str, path_var: Option<&OsStr>, extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    if cmd.contains(['/', '\\']) || cmd.contains("..") {
        return None;
    }
    let names = platform::exe_names(cmd);
    path_var
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .chain(extra_dirs.iter().cloned())
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::{find, locate};
    use crate::platform;
    use std::env::join_paths;
    use std::path::{Path, PathBuf};

    fn bin(dir: &Path, cmd: &str) -> PathBuf {
        std::fs::create_dir_all(dir).expect("create dir");
        let path = dir.join(&platform::exe_names(cmd)[0]);
        std::fs::write(&path, b"x").expect("write bin");
        path
    }

    #[test]
    fn path_entries_first_then_extra_dirs() {
        let root = std::env::temp_dir().join(format!("popeditor-discover-{}", std::process::id()));
        let (a, b, extra) = (root.join("a"), root.join("b"), root.join("extra"));
        let first = bin(&a, "claude");
        bin(&b, "claude");
        let in_extra = bin(&extra, "claude");
        let path = join_paths([&a, &b]).expect("join");
        let no_hit = join_paths([root.join("none")]).expect("join");
        let extras = [extra];

        let got = [
            find("claude", Some(&path), &extras),
            find("claude", Some(&no_hit), &extras),
            find("claude", None, &extras),
            find("codex", Some(&path), &extras),
        ];
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(
            got,
            [Some(first), Some(in_extra.clone()), Some(in_extra), None]
        );
    }

    #[test]
    fn relative_and_empty_path_entries_are_skipped() {
        // Windows 미수행(단계 7 .cmd 판): exe_names 가 확장자를 붙여 Cargo.toml 이 후보가 못 돼 검사가 공허하다.
        if !platform::fake_cli_supported() {
            return;
        }
        // cargo test 의 작업 폴더는 크레이트 루트라 상대 경로로는 Cargo.toml 이 보인다.
        assert!(Path::new("Cargo.toml").is_file());
        let rel = join_paths(["", ".", "src/.."]).expect("join");
        assert_eq!(find("Cargo.toml", Some(&rel), &[PathBuf::from(".")]), None);
    }

    #[test]
    fn cmd_with_path_separator_or_dotdot_is_none() {
        let root =
            std::env::temp_dir().join(format!("popeditor-discover-sep-{}", std::process::id()));
        let sub = root.join("sub");
        let hit = bin(&sub, "claude");
        let path = join_paths([&root]).expect("join");
        // 검사가 없으면 "sub/claude" 는 root 에서 sub 안 파일을 찾는다.
        let reachable = root.join(&platform::exe_names("sub/claude")[0]).is_file();
        let got =
            ["sub/claude", "sub\\claude", "../claude", ".."].map(|cmd| find(cmd, Some(&path), &[]));
        let plain = find("claude", join_paths([&sub]).ok().as_deref(), &[]);
        std::fs::remove_dir_all(&root).expect("cleanup");

        assert!(reachable);
        assert_eq!(got, [None, None, None, None]);
        assert_eq!(plain, Some(hit));
    }

    #[test]
    fn locate_missing_command_is_none() {
        let name = format!("popeditor-no-such-cli-{}", std::process::id());
        assert_eq!(locate(&name), None);
    }
}
