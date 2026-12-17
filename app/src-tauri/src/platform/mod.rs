// platform: OS 차이(baseline D3·D4). OS 분기(`#[cfg]`)는 이 모듈 안에만 둔다.
// 이 파일은 시그니처와 구현 파일 선택만 둔다(Windows → windows.rs·windows_cred.rs, 그 밖 → other.rs,
// Linux 치명 대화상자·AppImage 환경 정리 → linux.rs, Linux 자격 증명 → linux_cred.rs. 테스트의 자격 증명은 Windows 밖이면 other.rs 메모리 대역).

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Child, Command};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_cred;
#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_cred;

#[cfg(all(target_os = "linux", not(test)))]
use linux_cred as cred_imp;
#[cfg(not(windows))]
use other as imp;
#[cfg(all(not(windows), any(test, not(target_os = "linux"))))]
use other::cred as cred_imp;
#[cfg(windows)]
use windows as imp;
#[cfg(windows)]
use windows_cred as cred_imp;

/// 치명 오류를 OS 기본 메시지 상자로 보여 주고 닫힐 때까지 기다린다. `message` 는 `코드: 문구` 형태.
/// 메인 스레드에서만 부른다(Linux GTK 제약). 띄울 수 없으면(Linux 화면 없음 등) WARN 만 남기고 바로 돌아온다.
/// Windows·Linux 외 OS 는 대화상자 없이 로그만 남긴다.
pub(crate) fn fatal_dialog(message: &str) {
    imp::fatal_dialog(message)
}

/// 치명 대화상자용 OS 언어 태그(F14, 판정은 `error::Lang::from_tag`). Unix 는 env `LC_ALL`→`LC_MESSAGES`→`LANG`
/// 중 처음 비지 않은 값(예 `ko_KR.UTF-8`), Windows 는 사용자 UI 언어의 로캘 이름(예 `ko-KR`). 없으면 빈 값(English).
pub(crate) fn os_language_tag() -> String {
    imp::os_language_tag()
}

/// 명령 이름 `cmd` 로 찾을 실행 파일 이름 후보(Windows `.exe/.cmd/.bat` 순, 그 밖은 이름 그대로).
pub(crate) fn exe_names(cmd: &str) -> Vec<OsString> {
    imp::exe_names(cmd)
}

/// PATH 다음에 볼 알려진 설치 폴더(환경변수가 없는 항목은 뺀다).
pub(crate) fn known_bin_dirs() -> Vec<PathBuf> {
    imp::known_bin_dirs()
}

/// 자식 프로세스 생성 전 준비: Windows 콘솔 창 없음, Unix 새 프로세스 그룹, Linux AppImage 환경변수 정리.
/// `kill_tree` 전에 반드시 거친다. `cmd` 의 환경변수를 다 정한 뒤에 부른다.
pub(crate) fn prepare_child(cmd: &mut Command) {
    imp::prepare_child(cmd)
}

/// `prepare_child` 로 띄운 자식과 그 자손을 강제로 끝내고 자식을 거둔다(Windows `taskkill /T /F`,
/// Unix 그룹 SIGKILL). 트리 종료가 실패하면 자식만 죽인다(WARN).
pub(crate) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    imp::kill_tree(child)
}

/// 이 프로세스의 메모리를 `bytes` 로 제한한다(되돌릴 수 없음). 넘는 할당은 실패해 이 프로세스만 죽는다.
/// Unix 는 주소 공간 상한(RLIMIT_AS soft·hard, 이미 더 낮으면 그대로), Windows 는 Job Object 의 프로세스 메모리 상한.
pub(crate) fn limit_own_memory(bytes: usize) -> std::io::Result<()> {
    imp::limit_own_memory(bytes)
}

/// 기본 브라우저로 `url` 을 연다(Windows `ShellExecuteW`, 그 밖 `xdg-open` — 셸 해석 없이 인자는 URL 하나).
/// 호출자는 `ai::links` 로 고른 주소만 넘긴다. 브라우저가 뜨기를 기다리지 않는다.
/// 셸 실행기가 프로그램·파일로 해석할 수 없게 `https://` 가 아니거나 보이는 ASCII 밖 글자가 있으면 InvalidInput.
pub(crate) fn open_url(url: &str) -> std::io::Result<()> {
    if !url.starts_with("https://") || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "url must be https and visible ASCII only",
        ));
    }
    imp::open_url(url)
}

/// OS 파일 관리자로 폴더 `path` 를 연다(Windows `ShellExecuteW`, 그 밖 `xdg-open` — 셸 해석 없이 인자는 경로 하나).
/// 파일을 기본 앱으로 열거나 실행하지 않게 절대 경로의 있는 폴더가 아니면 InvalidInput. 창이 뜨기를 기다리지 않는다.
pub(crate) fn open_folder(path: &Path) -> std::io::Result<()> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "folder must be an existing absolute directory",
        ));
    }
    imp::open_folder(path)
}

/// 이 컴퓨터의 절대 경로인지(출력 폴더 저장·사용 판정). Windows 는 드라이브 문자 경로(`C:\…`)만 —
/// UNC(`\\server\share`·`//server/share`)·`\\?\`·`\\.\` 장치 경로는 아님. Unix 에는 접두사가 없어 절대 경로면 된다.
pub(crate) fn is_local_absolute(path: &Path) -> bool {
    path.is_absolute()
        && match path.components().next() {
            Some(Component::Prefix(p)) => matches!(p.kind(), Prefix::Disk(_)),
            _ => true,
        }
}

/// `is_local_absolute` 에 걸린 폴더의 E_FORMAT `example`.
#[cfg(windows)]
pub(crate) const LOCAL_DIR_EXAMPLE: &str = r"C:\Users";
#[cfg(not(windows))]
pub(crate) const LOCAL_DIR_EXAMPLE: &str = "/home";

/// 출력 파일 경로가 넘은 OS 한도(F9 예외). `Name` → E_NAME_TOO_LONG, `Path` → E_PATH_TOO_LONG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathLimit {
    Name,
    Path,
}

/// Unix (이름, 전체) 최대 바이트: NAME_MAX 255, PATH_MAX 4096 은 끝 NUL 포함이라 4095.
#[cfg_attr(
    all(windows, not(test)),
    expect(dead_code, reason = "Unix 구현과 시험만 쓴다")
)]
const UNIX_MAX: (usize, usize) = (255, 4095);
/// Windows (이름, 전체) 최대 UTF-16 단위: 구성 요소 255, MAX_PATH 260 은 끝 NUL 포함이라 259(긴 경로는 쓰지 않음).
#[cfg_attr(
    all(not(windows), not(test)),
    expect(dead_code, reason = "Windows 구현과 시험만 쓴다")
)]
const WINDOWS_MAX: (usize, usize) = (255, 259);

/// 쓰기 전에 출력 파일 `path`(폴더 + 확장자·타일 접미사까지 붙인 최종 이름)를 OS 한도와 견준다. 자르지 않는다(F9).
/// 이름(마지막 조각)을 먼저 본다. Unix 는 바이트(한글 한 글자 3바이트), Windows 는 UTF-16 단위로 센다.
pub(crate) fn check_output_path(path: &Path) -> Result<(), PathLimit> {
    imp::check_output_path(path)
}

fn check_lengths(
    name_len: usize,
    path_len: usize,
    (name_max, path_max): (usize, usize),
) -> Result<(), PathLimit> {
    if name_len > name_max {
        Err(PathLimit::Name)
    } else if path_len > path_max {
        Err(PathLimit::Path)
    } else {
        Ok(())
    }
}

/// PC 폰트를 훑을 OS 폰트 폴더(F20). Linux 는 fontconfig 기본 4곳 고정(홈을 못 구하면 홈 쪽 둘은 뺌), Windows 는
/// 시스템 폰트 폴더·`%LOCALAPPDATA%\Microsoft\Windows\Fonts`, 그 밖 OS 는 빈 목록. 없거나 못 읽는 폴더는 거르지
/// 않는다(훑는 쪽이 건너뜀). 같은 경로는 처음 한 번만.
pub(crate) fn font_dirs() -> Vec<PathBuf> {
    unique(imp::font_dirs())
}

/// PC 폰트 파일을 읽기 전용으로 연다(F20). 호출자는 이 핸들의 `metadata()` 로 일반 파일·크기를 본다(경로를 본 뒤
/// 다시 여는 사이의 바꿔치기 방지). Unix 는 `O_NONBLOCK`(FIFO·장치에서 멈추지 않음)·`O_NOFOLLOW`(마지막 조각이
/// 링크면 실패 — 링크는 호출자가 실제 경로를 넘긴다)·`O_CLOEXEC`, Windows 는 보통 열기(링크 정책은 호출자의 실제 경로 확인).
pub(crate) fn open_font_file(path: &Path) -> std::io::Result<std::fs::File> {
    imp::open_font_file(path)
}

fn unique(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// PDF 대비책으로 실행 중 불러오는 pdfium 라이브러리 파일 이름(Windows `pdfium.dll`, 그 밖 `libpdfium.so`).
pub(crate) fn pdfium_library_name() -> &'static str {
    imp::pdfium_library_name()
}

// 자격 증명: Windows 는 자격 증명 관리자(일반 자격 증명, 이 PC 에 유지), Linux 는 시스템 키링 기본 컬렉션(저장만
// 잠금 해제 창을 최대 30초 기다림, 읽기·삭제는 잠겨 있으면 창 없이 실패), 그 밖은 Unsupported.
// `target` 은 `popeditor` 로 시작해야 한다(다른 앱 항목을 덮거나 지우지 못하게). 예: `popeditor:claude`.
// 오류에는 OS 코드만 담고 비밀은 넣지 않는다.

/// 자격 증명 target 최대 길이(문자 수).
const CRED_TARGET_MAX_CHARS: usize = 256;

/// target 검사(OS 호출 전, 모든 OS 공통): 비어 있지 않음·NUL 없음·`popeditor` 접두·256자 이하.
fn check_cred_target(target: &str) -> std::io::Result<()> {
    if target.starts_with("popeditor")
        && !target.contains('\0')
        && target.chars().count() <= CRED_TARGET_MAX_CHARS
    {
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        format!("invalid credential target: must start with \"popeditor\", no NUL, max {CRED_TARGET_MAX_CHARS} chars"),
    ))
}

/// `target` 에 `secret` 을 쓴다(있으면 덮어쓴다). 빈 비밀·잘못된 target 은 InvalidInput.
/// Windows 는 UTF-16 바이트가 2560 바이트를 넘으면 InvalidInput.
pub(crate) fn cred_write(target: &str, secret: &str) -> std::io::Result<()> {
    check_cred_target(target)?;
    if secret.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "credential secret is empty",
        ));
    }
    #[cfg(test)]
    {
        let mut fail = CRED_FAIL_NEXT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = fail.iter().position(|t| t == target) {
            fail.swap_remove(i);
            return Err(std::io::Error::other(
                "credential write failed (test injection)",
            ));
        }
    }
    #[cfg(test)]
    if !cred_unlock()? {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    cred_imp::cred_write(target, secret)
}

/// `target` 의 비밀. 없으면 `Ok(None)`.
pub(crate) fn cred_read(target: &str) -> std::io::Result<Option<String>> {
    check_cred_target(target)?;
    #[cfg(test)]
    check_test_lock(target)?;
    cred_imp::cred_read(target)
}

/// `target` 을 지운다. 없어도 `Ok`.
pub(crate) fn cred_delete(target: &str) -> std::io::Result<()> {
    check_cred_target(target)?;
    #[cfg(test)]
    check_test_lock(target)?;
    cred_imp::cred_delete(target)
}

/// 저장한 비밀의 상태. `Locked` 는 Linux 에서만, `Readable` 은 Linux·Windows 에서만 나온다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) enum CredStatus {
    Missing,
    Readable,
    Locked,
}

/// `target` 의 상태(잠금 해제 창을 띄우지 않음). 키 저장소 자체가 없으면 `Missing`, 그 밖의 실패는 오류.
pub(crate) fn cred_status(target: &str) -> std::io::Result<CredStatus> {
    check_cred_target(target)?;
    let status = cred_imp::cred_status(target)?;
    #[cfg(test)]
    if status == CredStatus::Readable && TEST_LOCK.get().is_some() {
        return Ok(CredStatus::Locked);
    }
    Ok(status)
}

/// 키 저장소 잠금을 푼다(Linux 는 잠겨 있으면 잠금 해제 창을 최대 30초 기다림, 그 밖은 할 일 없이 `Ok(true)`).
/// 열려 있으면 `Ok(true)`, 사용자가 거절하거나 시간이 지나면 `Ok(false)`, 키링 없음(NotFound) 등 그 밖의 실패는 오류.
pub(crate) fn cred_unlock() -> std::io::Result<bool> {
    #[cfg(test)]
    match TEST_LOCK.get() {
        Some(false) => return Ok(false),
        _ => TEST_LOCK.set(None),
    }
    cred_imp::cred_unlock()
}

#[cfg(test)]
thread_local! {
    /// 테스트용 잠김 흉내. None 열림, Some(창의 답) 잠김. 스레드 단위라 병렬 테스트끼리 간섭하지 않는다.
    static TEST_LOCK: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// 테스트용(모든 OS 공통): 이 스레드에서 본 키 저장소를 잠근다. 이후 `cred_unlock`·`cred_write` 가 띄우는 창은
/// `accept` 로 답하고, true 면 그때 풀린다. `accept` 를 true 로 다시 잠가 두면 창이 떴는지도 알 수 있다(떴으면 풀림).
#[cfg(test)]
pub(crate) fn cred_test_lock(accept: bool) {
    TEST_LOCK.set(Some(accept));
}

/// 잠긴 실제 키링과 같게: 저장한 항목의 읽기·삭제는 PermissionDenied, 없는 항목은 통과.
#[cfg(test)]
fn check_test_lock(target: &str) -> std::io::Result<()> {
    match cred_status(target)? {
        CredStatus::Locked => Err(std::io::ErrorKind::PermissionDenied.into()),
        _ => Ok(()),
    }
}

/// 테스트용 실패 주입 대상(정확히 같은 target 만, 한 번씩). target 단위라 병렬 테스트끼리 간섭하지 않는다.
#[cfg(test)]
static CRED_FAIL_NEXT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// 테스트용: 다음 `cred_write(target, _)` 한 번을 저장소에 닿기 전에 실패시킨다(모든 OS 공통).
#[cfg(test)]
pub(crate) fn cred_fail_next_write(target: &str) {
    CRED_FAIL_NEXT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(target.to_owned());
}

/// 테스트용 가짜 CLI 를 `dir` 에 쓰고 경로를 돌려준다(Unix `#!/bin/sh` + 실행 권한, Windows `.cmd`).
#[cfg(test)]
pub(crate) fn write_fake_cli(dir: &std::path::Path, name: &str, script_body: &str) -> PathBuf {
    imp::write_fake_cli(dir, name, script_body)
}

/// 테스트용: sh 본문 가짜 CLI·`/proc` 검사가 통하는 OS 인지(Windows `.cmd` 판은 단계 7).
#[cfg(test)]
pub(crate) fn fake_cli_supported() -> bool {
    cfg!(unix)
}

/// 테스트용 가짜 CLI spawn. 방금 쓴 파일의 쓰기 fd 가 다른 테스트 스레드의 fork 에 잠깐 상속되면
/// `ExecutableFileBusy`(ETXTBSY)가 나므로 그때만 20ms 간격 최대 10회 다시 시도한다.
#[cfg(test)]
pub(crate) fn spawn_fake_cli(cmd: &mut Command) -> std::io::Result<Child> {
    let mut retries = 0;
    loop {
        match cmd.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && retries < 10 => {
                retries += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
