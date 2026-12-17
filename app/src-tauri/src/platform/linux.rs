// platform(Linux 전용): AppImage 환경변수 정리(linux-release L2), 치명 대화상자(L3), PC 폰트 폴더(F20).

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use gtk::prelude::{DialogExt, GtkWindowExt};

pub(super) fn fatal_dialog(message: &str) {
    if let Err(e) = gtk::init() {
        log::warn!(target: "platform", "fatal dialog not shown err={e}");
        return;
    }
    let dialog = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::empty(),
        gtk::MessageType::Error,
        gtk::ButtonsType::Ok,
        message,
    );
    dialog.set_title("popEditor");
    dialog.run();
}

/// AppRun 이 넣는 값 중 경로 목록이 아니라 통째로 지울 변수.
const APPIMAGE_VARS: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "PYTHONDONTWRITEBYTECODE",
];

/// 자식이 AppImage 안 라이브러리·실행 파일을 쓰지 않게, 물려줄 변수에서 `APPDIR` 아래 항목을 뺀다(그 변수의 빈 항목도).
/// 남는 게 없으면 변수를 지운다. `APPDIR` 이 절대 경로가 아니거나 `/`(모든 경로가 걸림)면 아무것도 안 한다.
/// `cmd` 에 이미 넣거나 지운 변수(API 키 등)는 건드리지 않으므로 그 뒤에 부른다.
pub(super) fn clean_appimage_env(cmd: &mut Command) {
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let Some(appdir) = appdir.filter(|p| p.is_absolute() && p.parent().is_some()) else {
        return;
    };
    for (name, value) in std::env::vars_os() {
        if cmd.get_envs().any(|(n, _)| n == name) {
            continue;
        }
        if APPIMAGE_VARS.iter().any(|v| name == *v) {
            cmd.env_remove(name);
            continue;
        }
        let mut items: Vec<PathBuf> = std::env::split_paths(&value).collect();
        if !items.iter().any(|p| p.starts_with(&appdir)) {
            continue;
        }
        items.retain(|p| !p.as_os_str().is_empty() && !p.starts_with(&appdir));
        match std::env::join_paths(items) {
            Ok(rest) if !rest.is_empty() => cmd.env(name, rest),
            _ => cmd.env_remove(name),
        };
    }
}

pub(super) fn font_dirs() -> Vec<PathBuf> {
    font_dirs_from(std::env::var_os("HOME"))
}

/// fontconfig 기본 폴더 4곳 고정(설정 파일·`fc-list` 안 씀). HOME 이 비었거나 상대 경로면(작업 폴더 기준이 되므로)
/// 홈 쪽 둘은 뺀다.
pub(super) fn font_dirs_from(home: Option<OsString>) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = home.map(PathBuf::from).filter(|h| h.is_absolute()) {
        dirs.extend([home.join(".local/share/fonts"), home.join(".fonts")]);
    }
    dirs
}

/// 테스트 프로세스의 환경을 바꾸지 않게, 테스트 실행 파일이 가짜 환경으로 자기 자신을 다시 실행하고(`appimage_role`)
/// 자식은 그 안에서 띄운다.
#[cfg(test)]
mod tests {
    use crate::platform::other::{kill_command, open_command};
    use crate::platform::{prepare_child, spawn_fake_cli, write_fake_cli};
    use std::process::{Command, Stdio};

    const ROLE: &str = "POPEDITOR_TEST_APPIMAGE_ROLE";
    const FAKE_OPENER: &str = "POPEDITOR_TEST_FAKE_OPENER";
    const LINK: &str = "https://claude.ai/oauth?a=1&b=$(id);c=`x`|d";

    /// `vars` 만 있는 환경의 앱이 `role` 테스트 안에서 띄운 자식의 출력(`child:` 줄, 정렬).
    fn child_env(role: &str, vars: &[(&str, &str)]) -> Vec<String> {
        let out = Command::new(std::env::current_exe().expect("test exe"))
            .args(["--ignored", "--nocapture", "--exact"])
            .arg(format!("platform::linux::tests::{role}"))
            .env_clear()
            .env(ROLE, "1")
            .envs(vars.iter().copied())
            .output()
            .expect("run test exe");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let seen = text.lines().filter_map(|l| l.strip_prefix("child:"));
        let mut seen: Vec<String> = seen.map(str::to_owned).collect();
        seen.sort();
        seen
    }

    #[test]
    #[ignore = "아래 테스트가 가짜 환경 안에서만 실행한다(혼자 돌리면 아무것도 안 함)"]
    fn appimage_role() {
        if std::env::var_os(ROLE).is_none() {
            return;
        }
        let mut plain = Command::new("/usr/bin/env");
        prepare_child(&mut plain);
        assert!(kill_command(1).get_envs().eq(plain.get_envs()), "kill env");

        let mut cmd = Command::new("/usr/bin/env");
        cmd.env_remove(ROLE)
            .env_remove("KEY_REMOVED")
            .env("KEY_SET", "mine");
        prepare_child(&mut cmd);
        let out = cmd.output().expect("run env");
        println!();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            println!("child:{line}");
        }
    }

    /// T1.7: 자식 환경에 AppImage 경로가 없고, 나머지 값과 호출자가 정한 변수는 그대로다.
    #[test]
    fn child_env_has_no_appimage_path() {
        let seen = child_env(
            "appimage_role",
            &[
                ("APPDIR", "/tmp/.mount_popX"),
                ("APPIMAGE", "/home/u/popEditor.AppImage"),
                ("ARGV0", "./popEditor.AppImage"),
                ("OWD", "/home/u"),
                ("GTK_THEME", "Adwaita:light"),
                ("PYTHONDONTWRITEBYTECODE", "1"),
                ("PATH", "/tmp/.mount_popX/usr/bin:/usr/bin::/bin"),
                ("LD_LIBRARY_PATH", "/tmp/.mount_popX/usr/lib/:"),
                ("PYTHONHOME", "/tmp/.mount_popX/usr/"),
                ("GTK_PATH", "/tmp/.mount_popX//usr/lib/gtk-3.0:/usr/lib/gtk"),
                ("KEY_SET", "/tmp/.mount_popX/a"),
                ("KEY_REMOVED", "/tmp/.mount_popX/a:/b"),
                ("SIBLING", "/tmp/.mount_popX2/a::/b"),
                ("HOME", "/home/u"),
            ],
        );
        assert_eq!(
            seen,
            [
                "GTK_PATH=/usr/lib/gtk",
                "HOME=/home/u",
                "KEY_SET=mine",
                "PATH=/usr/bin:/bin",
                "SIBLING=/tmp/.mount_popX2/a::/b",
            ]
        );
    }

    #[test]
    fn child_env_is_kept_without_usable_appdir() {
        let kept = ["GTK_THEME=x", "KEY_SET=mine", "PATH=rel/bin::/bin"];
        let vars = [("GTK_THEME", "x"), ("PATH", "rel/bin::/bin")];
        assert_eq!(child_env("appimage_role", &vars), kept);
        for appdir in ["rel", "/"] {
            let seen = child_env("appimage_role", &[vars[0], vars[1], ("APPDIR", appdir)]);
            assert_eq!(seen[0], format!("APPDIR={appdir}"));
            assert_eq!(seen[1..], kept);
        }
    }

    #[test]
    #[ignore = "아래 테스트가 가짜 환경 안에서만 실행한다(혼자 돌리면 아무것도 안 함)"]
    fn open_url_role() {
        let Some(fake) = std::env::var_os(FAKE_OPENER) else {
            return;
        };
        let mut cmd = open_command(fake.as_ref(), LINK);
        cmd.env_remove(ROLE)
            .env_remove(FAKE_OPENER)
            .stdout(Stdio::piped());
        let out = spawn_fake_cli(&mut cmd).and_then(|c| c.wait_with_output());
        println!();
        for line in String::from_utf8_lossy(&out.expect("run fake opener").stdout).lines() {
            println!("child:{line}");
        }
    }

    /// T1.7: xdg-open 자리의 가짜 실행 파일이 셸 해석 없이 URL 을 인자 하나로 받고, 환경에 AppImage 경로가 없다.
    #[test]
    fn open_url_passes_one_arg_without_appimage_env() {
        let dir = std::env::temp_dir().join(format!("popeditor-opener-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        let body = r#"echo "argc=$#"; printf 'arg=%s\n' "$@"; env"#;
        let fake = write_fake_cli(&dir, "xdg-open", body);
        let seen = child_env(
            "open_url_role",
            &[
                ("APPDIR", "/tmp/.mount_popX"),
                ("APPIMAGE", "/home/u/popEditor.AppImage"),
                ("PATH", "/tmp/.mount_popX/usr/bin:/usr/bin:/bin"),
                ("LD_LIBRARY_PATH", "/tmp/.mount_popX/usr/lib"),
                (FAKE_OPENER, fake.to_str().expect("utf-8 path")),
            ],
        );
        std::fs::remove_dir_all(&dir).expect("cleanup");

        for want in [
            "argc=1".to_owned(),
            format!("arg={LINK}"),
            "PATH=/usr/bin:/bin".into(),
        ] {
            assert!(seen.contains(&want), "{want} not in {seen:?}");
        }
        let leaked = |l: &String| l.contains(".mount_popX") || l.starts_with("APPIMAGE=");
        assert!(!seen.iter().any(leaked), "{seen:?}");
    }

    const DIALOG_ROLE: &str = "POPEDITOR_TEST_DIALOG_ROLE";
    const MESSAGE: &str = "E_DATA_DIR: /x/100%s <b>를 만들 수 없습니다";

    /// `launcher` 로 `dialog_role` 을 실행한 출력. 개발자의 화면·세션 버스를 물려주지 않고 60초 안에 끝나야 한다.
    fn run_dialog(launcher: &[&str], role: &str) -> String {
        let out = Command::new("timeout")
            .arg("60")
            .args(launcher)
            .arg(std::env::current_exe().expect("test exe"))
            .args(["--ignored", "--nocapture", "--exact"])
            .arg("platform::linux::tests::dialog_role")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("DBUS_SESSION_BUS_ADDRESS", "disabled:")
            .env("NO_AT_BRIDGE", "1")
            .env("GSETTINGS_BACKEND", "memory")
            .env(DIALOG_ROLE, role)
            .output()
            .expect("run test exe");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success() && text.contains("1 passed"),
            "role={role} {} {text}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    struct StdoutLog;

    impl log::Log for StdoutLog {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            println!("\nlog:{} {}", r.level(), r.args());
        }
        fn flush(&self) {}
    }

    /// 뜬 대화상자를 찾아 문구를 출력하고 사용자처럼 닫는다(`close` 창 닫기, `ok` 버튼). 아직 없으면 false.
    fn dismiss_dialog(role: &str) -> bool {
        use gtk::prelude::*;
        let shown = gtk::Window::list_toplevels().into_iter().find_map(|w| {
            let dialog = w.downcast::<gtk::MessageDialog>().ok()?;
            dialog.is_mapped().then_some(dialog)
        });
        let Some(dialog) = shown else { return false };
        let title = dialog.title().unwrap_or_default();
        println!("\nshown:{title}|{}", dialog.text().unwrap_or_default());
        if role == "close" {
            dialog.close();
        } else {
            let ok = dialog.widget_for_response(gtk::ResponseType::Ok);
            let ok = ok.and_downcast::<gtk::Button>().expect("ok button");
            ok.clicked();
        }
        true
    }

    #[test]
    #[ignore = "아래 두 테스트가 격리된 화면 안에서만 실행한다(혼자 돌리면 아무것도 안 함)"]
    fn dialog_role() {
        let Ok(role) = std::env::var(DIALOG_ROLE) else {
            return;
        };
        log::set_logger(&StdoutLog).expect("set logger");
        log::set_max_level(log::LevelFilter::Warn);
        if role != "no-display" {
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                match dismiss_dialog(&role) {
                    true => gtk::glib::ControlFlow::Break,
                    false => gtk::glib::ControlFlow::Continue,
                }
            });
        }
        crate::platform::fatal_dialog(MESSAGE);
        println!("\nreturned");
    }

    #[test]
    fn fatal_dialog_without_display_warns_and_returns() {
        let text = run_dialog(&[], "no-display");
        assert!(
            text.contains("log:WARN fatal dialog not shown err="),
            "{text}"
        );
        assert!(text.contains("\nreturned"), "{text}");
    }

    /// T1.2 Linux: 대화상자가 문구 그대로 뜨고, 창을 닫거나 버튼을 누르면 돌아온다.
    #[test]
    #[ignore = "xvfb-run 필요"]
    fn fatal_dialog_shows_and_returns_when_closed() {
        for role in ["close", "ok"] {
            let text = run_dialog(&["xvfb-run", "-a", "env", "GDK_BACKEND=x11"], role);
            let shown = text.find(&format!("shown:popEditor|{MESSAGE}\n"));
            let returned = text.find("\nreturned");
            assert!(shown.is_some() && shown < returned, "{text}");
            assert!(!text.contains("log:"), "{text}");
        }
    }
}
