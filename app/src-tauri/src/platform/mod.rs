// platform: OS 차이(baseline D3·D4). OS 분기(`#[cfg]`)는 이 모듈 안에만 둔다.
// 이 파일은 시그니처와 구현 파일 선택만 둔다(Windows → windows.rs, 그 밖 → other.rs).

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command};

#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use other as imp;
#[cfg(windows)]
use windows as imp;

/// 치명 오류를 OS 기본 메시지 상자로 보여 주고 닫힐 때까지 기다린다. `message` 는 `코드: 문구` 형태.
/// Windows 외 OS 는 대화상자 없이 로그만 남긴다.
pub(crate) fn fatal_dialog(message: &str) {
    imp::fatal_dialog(message)
}

/// 명령 이름 `cmd` 로 찾을 실행 파일 이름 후보(Windows `.exe/.cmd/.bat` 순, 그 밖은 이름 그대로).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai discover(F2 단계 5)가 호출할 crate 진입점")
)]
pub(crate) fn exe_names(cmd: &str) -> Vec<OsString> {
    imp::exe_names(cmd)
}

/// PATH 다음에 볼 알려진 설치 폴더(환경변수가 없는 항목은 뺀다).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai discover(F2 단계 5)가 호출할 crate 진입점")
)]
pub(crate) fn known_bin_dirs() -> Vec<PathBuf> {
    imp::known_bin_dirs()
}

/// 자식 프로세스 생성 전 준비: Windows 콘솔 창 없음, Unix 새 프로세스 그룹. `kill_tree` 전에 반드시 거친다.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai exec(F2 단계 5)가 호출할 crate 진입점")
)]
pub(crate) fn prepare_child(cmd: &mut Command) {
    imp::prepare_child(cmd)
}

/// `prepare_child` 로 띄운 자식과 그 자손을 강제로 끝내고 자식을 거둔다(Windows `taskkill /T /F`,
/// Unix 그룹 SIGKILL). 트리 종료가 실패하면 자식만 죽인다(WARN).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai exec(F2 단계 5)가 호출할 crate 진입점")
)]
pub(crate) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    imp::kill_tree(child)
}

/// 테스트용 가짜 CLI 를 `dir` 에 쓰고 경로를 돌려준다(Unix `#!/bin/sh` + 실행 권한, Windows `.cmd`).
#[cfg(test)]
pub(crate) fn write_fake_cli(dir: &std::path::Path, name: &str, script_body: &str) -> PathBuf {
    imp::write_fake_cli(dir, name, script_body)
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
