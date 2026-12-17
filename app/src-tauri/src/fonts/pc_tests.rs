use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::*;
use crate::fonts::check::tests::{builtin_data, renamed};
use crate::fonts::store::tests::TempDir;

const REGULAR: &str = "Pretendard-Regular.otf";

fn be16(font: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([font[at], font[at + 1]])
}

fn be32(font: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]])
}

/// 테이블 디렉터리 레코드 시작 위치(단일 폰트).
fn record(font: &[u8], tag: &[u8; 4]) -> usize {
    (0..be16(font, 4) as usize)
        .map(|i| 12 + i * 16)
        .find(|&at| &font[at..at + 4] == tag)
        .unwrap()
}

/// `Pretendard` 를 같은 길이(10자) 이름으로 바꾼 Regular 사본.
fn named(family: &str) -> Vec<u8> {
    renamed(REGULAR, "Pretendard", family)
}

/// cmap 이 없는 사본 — 한글 미지원.
fn without_hangul(mut font: Vec<u8>) -> Vec<u8> {
    let at = record(&font, b"cmap");
    font[at..at + 4].copy_from_slice(b"cmaq");
    font
}

/// face `i` 가 `bodies[i % len]` 을 가리키는 모음(TTC). 테이블 위치에 각 몸통 시작을 더한다.
fn ttc(bodies: &[&[u8]], faces: u32) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&faces.to_be_bytes());
    let mut base = 12 + 4 * faces as usize;
    let (mut starts, mut tail) = (Vec::new(), Vec::new());
    for body in bodies {
        starts.push(base as u32);
        let mut moved = body.to_vec();
        for i in 0..be16(body, 4) as usize {
            let at = 12 + i * 16 + 8;
            moved[at..at + 4].copy_from_slice(&(be32(body, at) + base as u32).to_be_bytes());
        }
        base += moved.len();
        tail.extend_from_slice(&moved);
    }
    for i in 0..faces as usize {
        out.extend_from_slice(&starts[i % starts.len()].to_be_bytes());
    }
    out.extend_from_slice(&tail);
    out
}

/// cmap 을 파일 끝 4MiB 0 바이트로 돌린 사본 — face 하나가 4MiB 를 읽는다.
fn huge_cmap(mut font: Vec<u8>) -> Vec<u8> {
    let at = record(&font, b"cmap");
    let start = font.len() as u32;
    font.resize(font.len() + (4 << 20), 0);
    font[at + 8..at + 12].copy_from_slice(&start.to_be_bytes());
    font[at + 12..at + 16].copy_from_slice(&(4u32 << 20).to_be_bytes());
    font
}

fn put(dir: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

fn families(list: &[PcFont]) -> Vec<(&str, u16)> {
    list.iter().map(|f| (f.family.as_str(), f.weight)).collect()
}

/// T20.1: ttf·otf·ttc(대소문자 무시)만, TTC 는 face 마다, 한글 위·이름순(대소문자 무시)·굵기순, 같은 (패밀리, 굵기)는 처음 것.
#[test]
fn t20_1_lists_faces_hangul_first_sorted() {
    let root = TempDir::new("pc-list");
    let r = &root.0;
    put(r, "a-bold.otf", builtin_data("Pretendard-Bold.otf"));
    let first = put(r, "b-regular.OTF", builtin_data(REGULAR));
    put(r, "c-regular-copy.otf", builtin_data(REGULAR));
    put(r, "Beta.ttf", &without_hangul(named("BetaSans01")));
    put(r, "sub/alpha.TTF", &named("alphaSans1"));
    let pair = ttc(&[&named("TtcFirst01"), &named("TtcSecnd01")], 2);
    let ttc_path = put(r, "sub/pair.ttc", &pair);
    put(r, "skip.woff", &named("WoffSans01"));
    put(r, "skip.txt", b"not a font");

    let list = scan(std::slice::from_ref(r));
    assert_eq!(
        families(&list),
        [
            ("alphaSans1", 400),
            ("Pretendard", 400),
            ("Pretendard", 700),
            ("TtcFirst01", 400),
            ("TtcSecnd01", 400),
            ("BetaSans01", 400),
        ]
    );
    assert!(list[..5].iter().all(|f| f.hangul) && !list[5].hangul);
    assert!(list.iter().all(|f| !f.variable));
    assert_eq!(list[1].path, first.canonicalize().unwrap());
    let faces: Vec<_> = list[3..5].iter().map(|f| (&f.path, f.face)).collect();
    let real = ttc_path.canonicalize().unwrap();
    assert_eq!(faces, [(&real, 0), (&real, 1)]);
}

/// id 는 실제 경로 + face 번호의 sha256 앞 16hex — 다시 훑어도 같고, face 마다 다르고, 마지막 목록에서 찾힌다.
#[test]
fn t20_1_ids_are_stable_and_found_in_last_list() {
    let root = TempDir::new("pc-ids");
    let dirs = vec![root.0.clone()];
    put(
        &root.0,
        "pair.ttc",
        &ttc(&[&named("TtcFirst01"), &named("TtcSecnd01")], 2),
    );
    let fonts = PcFonts::with_scan(move || scan(&dirs));
    assert!(fonts.find("0123456789abcdef").is_none());

    let list = fonts.refresh();
    assert_eq!(list.len(), 2);
    for f in list.iter() {
        assert_eq!(f.id.len(), 16);
        assert!(f
            .id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        assert_eq!(fonts.find(&f.id).as_ref(), Some(f));
    }
    assert_ne!(list[0].id, list[1].id);
    assert_eq!(fonts.refresh(), list);
    assert!(PcFonts::new().find(&list[0].id).is_none());
}

/// 매번 다시 읽는다 — 새로 넣은 파일이 다음 훑기에 보인다.
#[test]
fn t20_1_refresh_sees_new_files() {
    let root = TempDir::new("pc-refresh");
    let dirs = vec![root.0.clone()];
    let fonts = PcFonts::with_scan(move || scan(&dirs));
    assert!(fonts.refresh().is_empty());
    put(&root.0, "new.otf", builtin_data(REGULAR));
    assert_eq!(families(&fonts.refresh()), [("Pretendard", 400)]);
}

/// 동시에 두 번 부르면 훑기는 하나만 돌고 늦게 온 쪽은 그 결과를 받는다.
#[test]
fn t20_1_concurrent_refresh_runs_once() {
    let runs = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let go_rx = Mutex::new(go_rx);
    let counted = Arc::clone(&runs);
    let fonts = Arc::new(PcFonts::with_scan(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        started_tx.send(()).unwrap();
        go_rx.lock().unwrap().recv().unwrap();
        scan(&[])
    }));
    let leader = thread::spawn({
        let fonts = Arc::clone(&fonts);
        move || fonts.refresh()
    });
    started_rx.recv().unwrap();
    let follower = thread::spawn({
        let fonts = Arc::clone(&fonts);
        move || fonts.refresh()
    });
    thread::sleep(Duration::from_millis(100));
    go_tx.send(()).unwrap();
    let (a, b) = (leader.join().unwrap(), follower.join().unwrap());
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

/// T20.5: 도는 훑기가 멈춰 있으면 뒤 호출은 대기 상한 뒤 마지막 목록(없으면 빈 목록)을 받고, 훑기는 그대로 돈다.
#[test]
fn t20_5_waiting_refresh_returns_after_wait_cap() {
    let (started_tx, started_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let go_rx = Mutex::new(go_rx);
    let root = TempDir::new("pc-wait");
    put(&root.0, "a.otf", builtin_data(REGULAR));
    let dirs = vec![root.0.clone()];
    let mut fonts = PcFonts::with_scan(move || {
        started_tx.send(()).unwrap();
        go_rx.lock().unwrap().recv().unwrap();
        scan(&dirs)
    });
    fonts.wait_cap = Duration::from_millis(100);
    let fonts = Arc::new(fonts);
    let leader = thread::spawn({
        let fonts = Arc::clone(&fonts);
        move || fonts.refresh()
    });
    started_rx.recv().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn({
        let fonts = Arc::clone(&fonts);
        move || tx.send(fonts.refresh()).unwrap()
    });
    let waited = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("waiter blocked past wait cap");
    assert!(waited.is_empty());
    assert!(!leader.is_finished());
    go_tx.send(()).unwrap();
    assert_eq!(families(&leader.join().unwrap()), [("Pretendard", 400)]);
}

/// 깊이 상한까지의 폴더만, 크기 상한을 넘는 파일은 열지 않음(유효한 앞부분 + 희소 꼬리).
#[test]
fn t20_1_depth_and_size_limits() {
    let limits = popeditor_core::limits::get();
    let root = TempDir::new("pc-depth");
    let deep: Vec<String> = (1..=limits.pc_font_dir_depth_max)
        .map(|i| format!("d{i}"))
        .collect();
    let deep = deep.join("/");
    put(&root.0, &format!("{deep}/ok.otf"), &named("DeepOkay01"));
    put(
        &root.0,
        &format!("{deep}/more/no.otf"),
        &named("TooDeep001"),
    );
    let big = put(&root.0, "big.ttf", &named("BigSans001"));
    File::options()
        .write(true)
        .open(&big)
        .unwrap()
        .set_len(limits.font_file_max_bytes as u64 + 1)
        .unwrap();
    put(&root.0, "edge.ttf", &named("EdgeSans01"));

    let list = scan(std::slice::from_ref(&root.0));
    assert_eq!(families(&list), [("DeepOkay01", 400), ("EdgeSans01", 400)]);
}

/// 파일 수 상한: 이름순으로 앞 파일들이 상한을 채우면 뒤 파일은 보지 않는다.
#[test]
fn t20_1_file_count_limit() {
    let max = popeditor_core::limits::get().pc_font_files_max;
    let root = TempDir::new("pc-cap");
    put(&root.0, "a/keep.otf", builtin_data(REGULAR));
    for i in 1..max {
        File::create(root.0.join(format!("a/f{i:06}.ttf"))).unwrap();
    }
    put(&root.0, "z/late.otf", &named("LateSans01"));
    assert_eq!(
        families(&scan(std::slice::from_ref(&root.0))),
        [("Pretendard", 400)]
    );
}

/// T20.5: 없는 폴더·손상·잘린 파일·읽기 총량 상한을 넘는 모음이 있어도 나머지 목록은 나온다.
#[test]
fn t20_5_broken_and_missing_are_skipped() {
    let root = TempDir::new("pc-broken");
    let r = &root.0;
    put(r, "garbage.ttf", b"\0\x01\0\0garbage");
    put(r, "empty.otf", b"");
    put(r, "half.otf", &builtin_data(REGULAR)[..4096]);
    put(r, "bad-faces.ttc", &ttc(&[&[0; 12]], 2));
    put(
        r,
        "budget-ok.ttc",
        &ttc(&[&huge_cmap(named("BudgetOk01"))], 3),
    );
    put(
        r,
        "budget-no.ttc",
        &ttc(&[&huge_cmap(named("BudgetNo01"))], 5),
    );
    put(r, "fine.otf", builtin_data(REGULAR));

    let dirs = [r.join("missing"), r.clone()];
    let (list, tally) = scan_with(&dirs, &CAPS);
    assert_eq!(families(&list), [("Pretendard", 400), ("BudgetOk01", 400)]);
    assert_eq!(count(&tally, "file_budget"), 1);
    assert_eq!(count(&tally, "read_budget"), 0);
}

/// T20.5(Unix): 못 읽는 폴더·파일은 건너뛴다.
#[cfg(unix)]
#[test]
fn t20_5_unreadable_dir_and_file_are_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let root = TempDir::new("pc-perm");
    let r = &root.0;
    put(r, "locked/inside.otf", &named("LockedDir1"));
    let file = put(r, "locked-file.otf", &named("LockedFil1"));
    put(r, "fine.otf", builtin_data(REGULAR));
    let mode = |p: &Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
    mode(&r.join("locked"), 0o000);
    mode(&file, 0o000);
    let list = scan(&[r.clone(), r.join("locked")]);
    mode(&r.join("locked"), 0o755);
    mode(&file, 0o644);
    assert_eq!(families(&list), [("Pretendard", 400)]);
}

fn count(tally: &Tally, why: &str) -> u32 {
    tally.0.get(why).copied().unwrap_or(0)
}

/// T20.5(Unix): `.ttf` 이름의 FIFO 는 열기에서 멈추지 않고 건너뛴다. 링크를 그대로 열면 실패한다(O_NOFOLLOW).
#[cfg(unix)]
#[test]
fn t20_5_fifo_is_skipped_without_blocking() {
    let root = TempDir::new("pc-fifo");
    let fifo = root.0.join("pipe.ttf");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.unwrap().success());
    put(&root.0, "fine.otf", builtin_data(REGULAR));
    let (tx, rx) = mpsc::channel();
    let dirs = vec![root.0.clone()];
    thread::spawn(move || tx.send(scan_with(&dirs, &CAPS)).unwrap());
    let (list, tally) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("scan blocked on FIFO");
    assert_eq!(families(&list), [("Pretendard", 400)]);
    assert_eq!(count(&tally, "not_file"), 1);

    let link = root.0.join("link.otf");
    std::os::unix::fs::symlink(root.0.join("fine.otf"), &link).unwrap();
    assert!(platform::open_font_file(&link).is_err());
}

/// T20.5: 항목 총수·폴더 수 상한에 걸리면 그 자리에서 멈추고 그때까지 모은 목록을 돌려준다.
#[test]
fn t20_5_entry_and_dir_caps_stop_with_partial_list() {
    let root = TempDir::new("pc-entries");
    put(&root.0, "a/keep.otf", builtin_data(REGULAR));
    put(&root.0, "z/late.otf", &named("LateSans01"));
    for i in 0..3 {
        put(&root.0, &format!("z/n{i}.txt"), b"x");
    }
    // 항목: 뿌리 2(a·z) + a 1 + z 4 = 7, 폴더: 뿌리·a·z = 3.
    let dirs = std::slice::from_ref(&root.0);
    for caps in [Caps { entries: 4, ..CAPS }, Caps { dirs: 2, ..CAPS }] {
        let (list, tally) = scan_with(dirs, &caps);
        assert_eq!(families(&list), [("Pretendard", 400)]);
        assert_eq!(count(&tally, "entries_cap"), 1);
    }
    let (list, tally) = scan_with(
        dirs,
        &Caps {
            entries: 7,
            dirs: 3,
            ..CAPS
        },
    );
    assert_eq!(list.len(), 2);
    assert_eq!(count(&tally, "entries_cap"), 0);
}

/// T20.5: 훑기 전체 읽기 예산을 넘으면 그 파일은 빼고 멈추며, 앞 파일 목록은 돌려준다.
#[test]
fn t20_5_total_read_budget_stops_with_partial_list() {
    let root = TempDir::new("pc-total");
    put(&root.0, "a.otf", builtin_data(REGULAR));
    put(&root.0, "b-huge.otf", &huge_cmap(named("HugeSans01")));
    put(&root.0, "c.otf", &named("LateSans01"));
    let caps = Caps {
        read_bytes: 2 << 20,
        ..CAPS
    };
    let (list, tally) = scan_with(std::slice::from_ref(&root.0), &caps);
    assert_eq!(families(&list), [("Pretendard", 400)]);
    assert_eq!(count(&tally, "read_budget"), 1);
}

/// T20.5: 시간 상한에 닿으면 멈추고 `time_cap` 을 한 번 센다.
#[test]
fn t20_5_time_cap_stops() {
    let root = TempDir::new("pc-time");
    put(&root.0, "a.otf", builtin_data(REGULAR));
    let caps = Caps {
        time: Duration::ZERO,
        ..CAPS
    };
    let (list, tally) = scan_with(std::slice::from_ref(&root.0), &caps);
    assert!(list.is_empty());
    assert_eq!(count(&tally, "time_cap"), 1);
}

/// Debug 에 경로가 드러나지 않는다.
#[test]
fn pc_font_debug_hides_path() {
    let root = TempDir::new("pc-debug");
    put(&root.0, "secret-place.otf", builtin_data(REGULAR));
    let list = scan(std::slice::from_ref(&root.0));
    let shown = format!("{:?}", list[0]);
    assert!(shown.contains("Pretendard"));
    let path = list[0].path.to_string_lossy();
    assert!(!shown.contains(path.as_ref()) && !shown.contains("secret-place"));
}

/// 링크: 실제 경로가 읽는 폴더 안이면 넣고(같은 실제 경로는 한 번), 밖·끊긴 링크·폴더 링크는 넣지 않는다.
#[cfg(unix)]
#[test]
fn t20_1_links_inside_only_once() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new("pc-link");
    let other = TempDir::new("pc-link-other");
    let outside = TempDir::new("pc-link-outside");
    let real = put(&root.0, "b/real.otf", builtin_data(REGULAR));
    symlink(&real, root.0.join("a-link.otf")).unwrap();
    let in_other = put(&other.0, "o.otf", &named("OtherRoot1"));
    symlink(&in_other, root.0.join("to-other.otf")).unwrap();
    let away = put(&outside.0, "x.otf", &named("OutsideF01"));
    symlink(&away, root.0.join("away.otf")).unwrap();
    symlink(root.0.join("gone.otf"), root.0.join("dangling.otf")).unwrap();
    symlink(&outside.0, root.0.join("outdir")).unwrap();

    let list = scan(&[root.0.clone(), other.0.clone()]);
    assert_eq!(families(&list), [("OtherRoot1", 400), ("Pretendard", 400)]);
    assert_eq!(list[1].path, real.canonicalize().unwrap());
    assert_eq!(list[0].path, in_other.canonicalize().unwrap());
}
