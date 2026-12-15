// assets::pdf 테스트 — 첫 페이지 PNG·캔버스 상한 축소·헤더/손상 E_FILE_BROKEN·자식 비정상 종료/시간 초과 = 참고만.
// PDF 는 코드로 만든 작은 바이트만. 그리기 자식은 이 테스트 실행 파일이 `child_role` 하나만 돌며 흉내 낸다.
use std::path::Path;

use super::*;
use crate::assets::pdf_child::max_side;
use crate::assets::pdfium;
use crate::assets::tests::{code, sample_pdf};
use crate::redact::SECRET_ENVS;

const ROLE: &str = "POPEDITOR_TEST_PDF_CHILD";
const ROLE_ARGS: [&str; 3] = ["--ignored", "--exact", "assets::pdf::tests::child_role"];

/// 테스트 자식: `role` 이 draw = 상한을 건 실제 그리기(`guard` + `serve`), crash = abort, hang = 멈춤,
/// self-exit = 300ms 타이머만 걸고 멈춤, mem = 상한을 걸고 그보다 크게 할당, nap = 입력을 읽지 않고 3초 뒤 끝,
/// env = 남아 있는 AI 키 env 개수를 종료 코드로.
fn role_command(role: &str) -> io::Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(ROLE_ARGS).env(ROLE, role);
    Ok(cmd)
}

pub(super) fn child_command() -> io::Result<Command> {
    role_command("draw")
}

/// libtest 가 PNG 앞에 찍는 "running 1 test" 를 버린다.
pub(super) fn child_stdout(out: Vec<u8>) -> Vec<u8> {
    match out.windows(PNG_SIG.len()).position(|w| w == PNG_SIG) {
        Some(i) => out[i..].to_vec(),
        None => out,
    }
}

#[test]
#[ignore = "pdf 테스트가 자식으로만 실행한다(혼자 돌리면 아무것도 안 함)"]
fn child_role() {
    let hang = || loop {
        thread::sleep(Duration::from_secs(60));
    };
    let guard = |after| pdf_child::guard(after).expect("child guard");
    match std::env::var(ROLE).as_deref() {
        Ok("draw") => {
            guard(Duration::from_secs(25));
            let (stdin, stdout) = (io::stdin().lock(), io::stdout().lock());
            std::process::exit(pdf_child::serve(stdin, stdout, pdfium::draw))
        }
        Ok("crash") => std::process::abort(),
        Ok("hang") => hang(),
        Ok("self-exit") => {
            guard(Duration::from_millis(300));
            hang()
        }
        Ok("mem") => {
            guard(Duration::from_secs(25));
            let big = vec![0u8; pdf_child::max_memory() + pdf_child::max_memory() / 2];
            std::hint::black_box(&big);
            std::process::exit(0)
        }
        Ok("nap") => {
            thread::sleep(Duration::from_secs(3));
            std::process::exit(0)
        }
        Ok("env") => {
            let left = SECRET_ENVS.iter().filter(|k| std::env::var_os(k).is_some());
            std::process::exit(left.count() as i32)
        }
        _ => {}
    }
}

fn run(cmd: io::Result<Command>, timeout: Duration) -> Result<(ExitStatus, Vec<u8>), String> {
    let pdf = sample_pdf(10, 10);
    run_child(cmd.unwrap(), &pdf, timeout, platform::kill_tree)
}

#[test]
fn child_exits_by_itself_after_its_own_timer() {
    let started = Instant::now();
    let (status, _) = run(role_command("self-exit"), Duration::from_secs(10)).unwrap();
    let took = started.elapsed();
    let code = status.code();
    assert!(code.is_some_and(|c| c != 0 && c != EXIT_BROKEN), "{status}");
    assert!(took < Duration::from_secs(5), "took={took:?}");
}

#[test]
fn child_over_memory_limit_dies_alone_and_is_reference_only() {
    let (status, _) = run(role_command("mem"), CHILD_TIMEOUT).unwrap();
    assert!(!status.success(), "{status}");
    let mem = role_command("mem");
    let r = first_page_with("m.pdf", &sample_pdf(10, 10), mem, CHILD_TIMEOUT);
    assert!(r.unwrap().is_none());
}

#[test]
fn ai_key_envs_are_not_passed_to_child() {
    let with_key = || {
        let mut cmd = role_command("env").unwrap();
        cmd.envs(SECRET_ENVS.map(|k| (k, "sk-test-not-real")));
        cmd
    };
    let (status, _) = run(Ok(with_key()), CHILD_TIMEOUT).unwrap();
    let all = SECRET_ENVS.len() as i32;
    assert_eq!(status.code(), Some(all), "control: the role sees every key");
    let mut cmd = with_key();
    remove_ai_keys(&mut cmd);
    let (status, _) = run(Ok(cmd), CHILD_TIMEOUT).unwrap();
    assert_eq!(status.code(), Some(0));
}

#[test]
fn failed_kill_does_not_wait_for_pipe_threads() {
    let started = Instant::now();
    let refuse = |_: &mut Child| Err(io::Error::other("kill refused (test)"));
    let input = vec![b' '; 4 << 20];
    let cmd = role_command("nap").unwrap();
    let why = run_child(cmd, &input, Duration::from_millis(300), refuse).unwrap_err();
    assert!(why.contains("kill=Err"), "{why}");
    let took = started.elapsed();
    assert!(took < Duration::from_secs(2), "took={took:?}");
}

#[test]
fn crashing_child_is_reference_only() {
    let crash = role_command("crash");
    let r = first_page_with("c.pdf", &sample_pdf(10, 10), crash, CHILD_TIMEOUT);
    assert!(r.unwrap().is_none());
}

#[test]
fn hanging_child_is_killed_at_timeout_and_reference_only() {
    let started = Instant::now();
    let timeout = Duration::from_millis(500);
    let r = first_page_with("h.pdf", &sample_pdf(10, 10), role_command("hang"), timeout);
    assert!(r.unwrap().is_none());
    let took = started.elapsed();
    assert!(took >= timeout, "took={took:?}");
    assert!(took < Duration::from_secs(10), "took={took:?}");
}

#[test]
fn area_over_4096_squared_is_scaled_down() {
    let s = pdf_child::scale(8000.0, 8000.0);
    let side = (8000.0 * s) as u32;
    assert!((4095..=4096).contains(&side), "side={side}");
    assert_eq!(pdf_child::scale(100.0, 100.0), 1.0);
}

#[test]
fn child_rejects_input_over_limit_without_output() {
    let big = io::repeat(b' ').take(max_input() as u64 + 1);
    let mut out = Vec::new();
    let exit = pdf_child::serve(big, &mut out, |_| panic!("fallback called"));
    assert!(exit != 0 && exit != EXIT_BROKEN, "exit={exit}");
    assert!(out.is_empty());
}

/// 폭 1pt·높이 10억pt: hayro 가 0px 로 줄여 못 그리는(참고만) PDF.
fn thin_pdf() -> Vec<u8> {
    sample_pdf(1, 1_000_000_000)
}

#[test]
fn missing_pdfium_library_is_reference_only() {
    let dir = std::env::temp_dir().join("popeditor-no-pdfium");
    let [beside, appimage] = pdfium::library_candidates(&dir);
    let name = platform::pdfium_library_name();
    assert_eq!(beside, dir.join(name));
    assert_eq!(appimage, dir.join("../lib/popeditor").join(name));
    assert!(pdfium::draw_with(&beside, &sample_pdf(10, 10)).is_none());
    // 테스트 실행 파일 폴더에는 라이브러리가 없다 → 대비책 없이 hayro 결과(참고만) 그대로.
    let mut out = Vec::new();
    let exit = pdf_child::serve(thin_pdf().as_slice(), &mut out, pdfium::draw);
    assert!(exit != 0 && exit != EXIT_BROKEN, "exit={exit}");
    assert!(out.is_empty());
}

#[test]
fn pdfium_is_not_called_when_hayro_draws() {
    let mut out = Vec::new();
    let pdf = sample_pdf(20, 10);
    let exit = pdf_child::serve(pdf.as_slice(), &mut out, |_| panic!("fallback called"));
    assert_eq!(exit, 0);
    assert_eq!(png_size(&out), (20, 10));
}

#[test]
fn hayro_failure_then_fallback_png_is_written() {
    fn stub(pdf: &[u8]) -> Option<Vec<u8>> {
        assert_eq!(pdf, thin_pdf().as_slice(), "fallback gets the same bytes");
        Some(PNG_SIG.to_vec())
    }
    let mut out = Vec::new();
    assert_eq!(pdf_child::serve(thin_pdf().as_slice(), &mut out, stub), 0);
    assert_eq!(out, PNG_SIG);
    let mut out = Vec::new();
    let broken = &b"%PDF-1.7\n\x00"[..];
    assert_eq!(pdf_child::serve(broken, &mut out, |_| None), EXIT_BROKEN);
    assert!(out.is_empty(), "both failed: hayro's code, no output");
}

/// 실제 라이브러리로만: `cargo test -p popeditor --lib -- --ignored pdfium_real <libpdfium 절대 경로>`.
#[test]
#[ignore = "pdfium 라이브러리 경로를 테스트 인자로 줄 때만"]
fn pdfium_real_library_draws_first_page() {
    let name = platform::pdfium_library_name();
    let lib = std::env::args().skip(1).find(|a| a.ends_with(name));
    let lib = lib.expect("pass the pdfium library path as a test argument");
    let png = pdfium::draw_with(Path::new(&lib), &sample_pdf(200, 100)).expect("drawn");
    assert_eq!(png_size(&png), (200, 100));
    let png = pdfium::draw_with(Path::new(&lib), &sample_pdf(20000, 100)).expect("drawn");
    let (w, _) = png_size(&png);
    assert!((16380..=16384).contains(&w), "w={w}");
}

fn drawn(name: &str, bytes: &[u8]) -> Asset<'static> {
    first_page(name, bytes).unwrap().expect("drawn")
}

fn png_size(png: &[u8]) -> (usize, usize) {
    let s = imagesize::blob_size(png).expect("png header");
    (s.width, s.height)
}

#[test]
fn first_page_is_drawn_at_page_size_as_png() {
    let a = drawn("a.pdf", &sample_pdf(200, 100));
    assert_eq!((a.ext, a.mime, a.w, a.h), ("png", "image/png", 200, 100));
    assert_eq!(png_size(&a.bytes), (200, 100));
}

#[test]
fn long_side_is_scaled_down_to_canvas_limit() {
    assert_eq!(max_side(), 16384.0);
    let a = drawn("wide.pdf", &sample_pdf(20000, 100));
    assert!(a.w <= 16384 && a.w >= 16380, "w={}", a.w);
    assert_eq!(png_size(&a.bytes), (a.w as usize, a.h as usize));
}

#[test]
fn missing_header_or_unreadable_pdf_is_e_file_broken() {
    let run = |b: &[u8]| code(first_page("b.ai", b).map(|a| a.map(|_| ())));
    assert_eq!(run(b"%!PS-Adobe-3.0 EPSF-3.0\n"), "E_FILE_BROKEN");
    assert_eq!(run(b""), "E_FILE_BROKEN");
    assert_eq!(run(b"%PDF-1.7\n\x00\x01\x02"), "E_FILE_BROKEN");
    let mut cut = sample_pdf(10, 10);
    cut.truncate(20);
    assert_eq!(run(&cut), "E_FILE_BROKEN");
}

#[test]
fn page_that_shrinks_to_zero_pixels_is_reference_only() {
    // 0×0 MediaBox 는 hayro 가 A4 로 그린다. 폭 1pt·높이 10억pt 는 축소하면 폭 0px 이 된다.
    let a4 = drawn("z.pdf", &sample_pdf(0, 0));
    assert_eq!((a4.w, a4.h), (595, 841));
    let thin = first_page("thin.pdf", &sample_pdf(1, 1_000_000_000));
    assert!(thin.unwrap().is_none());
}
