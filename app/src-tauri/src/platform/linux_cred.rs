// platform(Linux) 자격 증명: 시스템 키링(Secret Service)의 기본 컬렉션. mod.rs 가 고른다. 시그니처·설명은 mod.rs.
// 기본 컬렉션이 없으면 만들지 않고 실패한다(메모리뿐인 session 컬렉션·파일로 넘어가지 않음).
// 비밀은 로그·오류 메시지에 넣지 않는다(오류는 종류와 D-Bus 오류 이름만, 로그는 대상 이름만).

use super::CredStatus;
use dbus_secret_service::{EncryptionType, Error, SecretService};
use std::collections::HashMap;
use std::io;

/// 저장·잠금 풀기 때 OS 잠금 해제 창을 기다리는 상한(초).
const PROMPT_SECS: u64 = 30;
/// 읽기·삭제·상태 조회는 잠금 해제 창을 띄우지 않는다.
const NO_PROMPT: u64 = 0;

/// 항목을 찾는 속성. 바꾸면 이미 저장한 키를 찾지 못한다.
fn attributes(target: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "popeditor"), ("target", target)])
}

/// 전송 암호화(Dh) 세션. 호출마다 응답 상한 2초(크레이트 고정값).
/// shortcut: 세션 버스 연결 자체에는 상한이 없다(크레이트가 창 대기 상한과 함께 받지 않음), 버스가 응답하지 않아
/// 키 저장·상태 확인이 멈춘다는 보고가 오면 다시 본다.
fn connect(prompt_secs: u64) -> Result<SecretService, Error> {
    SecretService::connect_with_max_prompt_timeout(EncryptionType::Dh, prompt_secs)
}

/// 잠김·창 닫음 PermissionDenied, 키링·기본 컬렉션 없음 NotFound, 무응답 TimedOut, 그 밖 Other.
fn io_error(e: Error) -> io::Error {
    let (kind, what) = match &e {
        Error::Prompt => (io::ErrorKind::PermissionDenied, "locked"),
        Error::NoResult => (io::ErrorKind::NotFound, "no default collection"),
        Error::Dbus(d) => {
            let name = d.name().unwrap_or("unnamed D-Bus error");
            let kind = match name {
                "org.freedesktop.Secret.Error.IsLocked" => io::ErrorKind::PermissionDenied,
                "org.freedesktop.DBus.Error.ServiceUnknown" => io::ErrorKind::NotFound,
                "org.freedesktop.DBus.Error.NoReply" => io::ErrorKind::TimedOut,
                _ => io::ErrorKind::Other,
            };
            (kind, name)
        }
        _ => (io::ErrorKind::Other, "unexpected reply"),
    };
    io::Error::new(kind, format!("secret service failed: {what}"))
}

pub(super) fn cred_write(target: &str, secret: &str) -> io::Result<()> {
    let write = || {
        let service = connect(PROMPT_SECS)?;
        let collection = service.get_default_collection()?;
        collection.ensure_unlocked()?;
        let label = format!("popEditor {target}");
        collection
            .create_item(
                &label,
                attributes(target),
                secret.as_bytes(),
                true,
                "text/plain",
            )
            .map(drop)
    };
    write().map_err(io_error)?;
    log::debug!(target: "platform", "credential written target={target:?}");
    Ok(())
}

pub(super) fn cred_read(target: &str) -> io::Result<Option<String>> {
    let read = || {
        let service = connect(NO_PROMPT)?;
        let collection = service.get_default_collection()?;
        let items = collection.search_items(attributes(target))?;
        items.first().map(|item| item.get_secret()).transpose()
    };
    let secret = read().map_err(io_error)?;
    log::debug!(target: "platform", "credential read target={target:?} found={}", secret.is_some());
    // FromUtf8Error 는 원문 바이트를 담고 있어 원인으로 싣지 않는다.
    secret
        .map(String::from_utf8)
        .transpose()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "credential secret is not UTF-8"))
}

pub(super) fn cred_delete(target: &str) -> io::Result<()> {
    let delete = || {
        let service = connect(NO_PROMPT)?;
        let collection = service.get_default_collection()?;
        let items = collection.search_items(attributes(target))?;
        items.iter().try_for_each(|item| item.delete())
    };
    delete().map_err(io_error)?;
    log::debug!(target: "platform", "credential deleted target={target:?}");
    Ok(())
}

/// 비밀은 읽지 않는다. 잠긴 키링도 항목 검색은 된다(gnome-keyring 실측, KWallet 은 확인 전).
pub(super) fn cred_status(target: &str) -> io::Result<CredStatus> {
    let find = || -> Result<CredStatus, Error> {
        let service = connect(NO_PROMPT)?;
        let collection = service.get_default_collection()?;
        let items = collection.search_items(attributes(target))?;
        Ok(match items.first() {
            None => CredStatus::Missing,
            Some(item) if item.is_locked()? => CredStatus::Locked,
            Some(_) => CredStatus::Readable,
        })
    };
    let status = match find().map_err(io_error) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => CredStatus::Missing,
        found => found?,
    };
    log::debug!(target: "platform", "credential status target={target:?} status={status:?}");
    Ok(status)
}

pub(super) fn cred_unlock() -> io::Result<bool> {
    let start = std::time::Instant::now();
    let unlock = || {
        connect(PROMPT_SECS)?
            .get_default_collection()?
            .ensure_unlocked()
    };
    let unlocked = match unlock() {
        Ok(()) => true,
        Err(Error::Prompt) => false,
        Err(e) => return Err(io_error(e)),
    };
    log::info!(target: "platform", "credential store unlock unlocked={unlocked} elapsed_ms={}", start.elapsed().as_millis());
    Ok(unlocked)
}

/// 실제 gnome-keyring 왕복. 개발자의 키링을 건드리지 않게, 테스트 실행 파일이 자기 자신을 임시 폴더·새 세션 버스
/// 안에서 다시 실행하고(`isolated_role`) 키링 호출은 그 안에서만 한다.
#[cfg(test)]
mod tests {
    use super::{cred_delete, cred_read, cred_status, cred_unlock, cred_write, CredStatus};
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    const ROLE: &str = "POPEDITOR_TEST_KEYRING_ROLE";
    const KEY: &str = "popeditor-test:k";
    const OTHER: &str = "popeditor-test:other";
    const SECRET: &str = "sk-second-value";
    const UNLOCKED: &str = "printf testpw | gnome-keyring-daemon --unlock --components=secrets";
    const LOCKED: &str = "gnome-keyring-daemon --start --components=secrets";
    /// 서비스 자동 실행 폴더가 없는 버스 = 키링이 없는 세션.
    const BARE_BUS: &str = r#"<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/>
<allow own="*"/></policy></busconfig>"#;

    /// 임시 HOME. 테스트가 어디서 끝나든 지운다.
    struct Root(PathBuf);

    impl Root {
        fn new() -> Self {
            use std::os::unix::fs::DirBuilderExt;
            let n = getrandom::u64().expect("random");
            let dir = std::env::temp_dir().join(format!("popeditor-keyring-{n:016x}"));
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .expect("create root");
            std::fs::write(dir.join("bus.conf"), BARE_BUS).expect("write bus.conf");
            Self(dir)
        }

        /// 새 세션 버스에서 `setup`(셸) 뒤 `isolated_role` 을 `role` 로 실행한다. 화면·HOME·버스 주소는 물려주지 않는다.
        fn run(&self, bus_args: &[&str], setup: &str, role: &str) {
            let test = "platform::linux_cred::tests::isolated_role";
            let script = format!("{setup} >/dev/null && \"$0\" --ignored --exact {test}");
            let out = Command::new("timeout")
                .args(["60", "dbus-run-session"])
                .args(bus_args)
                .args(["--", "sh", "-c", &script])
                .arg(std::env::current_exe().expect("test exe"))
                .current_dir(&self.0)
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &self.0)
                .env("XDG_DATA_HOME", &self.0)
                .env("XDG_RUNTIME_DIR", &self.0)
                .env(ROLE, role)
                .output()
                .expect("run dbus-run-session");
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success() && text.contains("1 passed"),
                "role={role} {text}\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_no_plain_secret(&self.0);
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            if let Err(e) = std::fs::remove_dir_all(&self.0) {
                eprintln!("keyring test cleanup failed dir={:?} err={e}", self.0);
            }
        }
    }

    fn assert_no_plain_secret(dir: &Path) {
        for entry in std::fs::read_dir(dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                assert_no_plain_secret(&path);
            } else if path.is_file() {
                let bytes = std::fs::read(&path).expect("read file");
                let found = bytes.windows(SECRET.len()).any(|w| w == SECRET.as_bytes());
                assert!(!found, "plain secret in {path:?}");
            }
        }
    }

    /// 저장·읽기·삭제가 모두 `kind` 로 실패하고, 읽기·삭제는 창을 기다리지 않으며, 오류에 비밀이 없다.
    fn assert_all_fail(kind: std::io::ErrorKind) {
        let start = Instant::now();
        let read = cred_read(KEY).expect_err("read");
        let delete = cred_delete(KEY).expect_err("delete");
        assert!(start.elapsed() < Duration::from_secs(5), "no prompt wait");
        let write = cred_write(KEY, SECRET).expect_err("write");
        for e in [read, delete, write] {
            assert_eq!(e.kind(), kind, "{e}");
            assert!(!format!("{e} {e:?}").contains(SECRET), "{e}");
        }
    }

    /// 저장한 항목(KEY)의 상태가 `key` 이고 없는 항목은 늘 없음이며, 조회는 창을 기다리지 않는다.
    fn assert_status(key: CredStatus) {
        let start = Instant::now();
        assert_eq!(cred_status(KEY).expect("status"), key);
        assert_eq!(cred_status(OTHER).expect("status"), CredStatus::Missing);
        assert!(start.elapsed() < Duration::from_secs(5), "no prompt wait");
    }

    #[test]
    #[ignore = "아래 두 테스트가 격리된 세션 안에서만 실행한다(혼자 돌리면 아무것도 안 함)"]
    fn isolated_role() {
        match std::env::var(ROLE).as_deref() {
            Ok("write") => {
                cred_write(KEY, "sk-first").expect("write");
                assert_eq!(cred_read(KEY).expect("read").as_deref(), Some("sk-first"));
                cred_write(KEY, SECRET).expect("overwrite");
                assert_eq!(cred_read(OTHER).expect("read"), None);
                assert_status(CredStatus::Readable);
            }
            Ok("locked") => {
                assert_status(CredStatus::Locked);
                assert!(!cred_unlock().expect("no window = refused"));
                assert_status(CredStatus::Locked);
                assert_all_fail(PermissionDenied);
            }
            Ok("delete") => {
                assert!(cred_unlock().expect("already open"));
                assert_status(CredStatus::Readable);
                assert_eq!(cred_read(KEY).expect("read").as_deref(), Some(SECRET));
                cred_delete(KEY).expect("delete");
                assert_eq!(cred_read(KEY).expect("read"), None);
                assert_status(CredStatus::Missing);
                cred_delete(KEY).expect("delete missing is ok");
            }
            Ok("missing") => {
                assert_status(CredStatus::Missing);
                assert_eq!(cred_unlock().expect_err("no keyring").kind(), NotFound);
                assert_all_fail(NotFound);
            }
            _ => {}
        }
    }

    #[test]
    #[ignore = "dbus-run-session·gnome-keyring-daemon 필요"]
    fn real_keyring_round_trip_survives_restart() {
        let root = Root::new();
        root.run(&[], UNLOCKED, "write");
        root.run(&[], LOCKED, "locked");
        root.run(&[], UNLOCKED, "delete");
    }

    /// T2.7 백엔드: 키링 서비스가 없거나 기본 컬렉션이 없으면 저장을 거부하고 파일에 키를 남기지 않는다.
    #[test]
    #[ignore = "dbus-run-session·gnome-keyring-daemon 필요"]
    fn missing_keyring_or_default_collection_rejects_write() {
        let root = Root::new();
        root.run(&["--config-file=bus.conf"], "true", "missing");
        root.run(&[], LOCKED, "missing");
    }
}
