// assets::pdf: 참고 PDF·PDF 호환 .ai(헤더 `%PDF-`) 판별과 첫 페이지 → PNG(render.md R6·명세 F5).
// 그리기는 자기 실행 파일을 숨은 모드(pdf_child)로 띄운 자식에서 한다: PDF 는 stdin, PNG 는 stdout.
// 20초 초과면 프로세스 트리를 끊고, 비정상 종료·출력 이상과 함께 참고만(None). 입력 50MB 상한은 mod 가 먼저, 자식이 다시.

use std::borrow::Cow;
use std::io::{self, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::pdf_child::{self, max_area_px, max_input, max_png_bytes, EXIT_BROKEN};
use super::{broken, Asset, Importer};
use crate::error::AppError;
use crate::platform;

const MAGIC: &[u8] = b"%PDF-";
const PNG_SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// 자식 그리기 시간 상한(R6 메인 결정).
const CHILD_TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(20);
/// 자식에게 넘기지 않는 AI 키 env. `ai/exec.rs` 의 `KNOWN_KEY_ENVS` 복제(assets 는 ai 를 참조하지 않는다 — 바뀌면 함께).
const AI_KEY_ENVS: [&str; 4] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
];

/// PDF·.ai 각 50MB(명세 F5).
pub(super) struct Pdfs;

impl Importer for Pdfs {
    fn exts(&self) -> &'static [&'static str] {
        &["pdf", "ai"]
    }

    fn max_bytes(&self) -> usize {
        max_input()
    }

    fn convert<'a>(
        &self,
        name: &str,
        _ext: &str,
        bytes: &'a [u8],
    ) -> Result<Option<Asset<'a>>, AppError> {
        first_page(name, bytes)
    }
}

pub(super) fn first_page(name: &str, bytes: &[u8]) -> Result<Option<Asset<'static>>, AppError> {
    first_page_with(name, bytes, child_command(), CHILD_TIMEOUT)
}

/// 헤더 `%PDF-` 가 없거나(PDF 호환 아닌 .ai 포함) 자식이 열 수 없음·페이지 없음이라 하면 E_FILE_BROKEN.
/// 그 밖에 못 그리면(실행 실패·시간 초과·비정상 종료·출력 이상) WARN 한 줄 후 None(배경 없이 참고만, 명세 F5).
/// 로그에는 파일 이름만(PDF 내용·경로·자식 stderr 없음).
fn first_page_with(
    name: &str,
    bytes: &[u8],
    cmd: io::Result<Command>,
    timeout: Duration,
) -> Result<Option<Asset<'static>>, AppError> {
    if !bytes.starts_with(MAGIC) {
        return Err(broken(name).with_cause("pdf header missing"));
    }
    let started = Instant::now();
    let ran = cmd.map_err(|e| format!("child command {e}"));
    let drawn = match ran.and_then(|cmd| run_child(cmd, bytes, timeout, platform::kill_tree)) {
        Ok((status, _)) if status.code() == Some(EXIT_BROKEN) => {
            return Err(broken(name).with_cause("pdf unreadable or has no pages"));
        }
        Ok((status, out)) if status.success() => {
            let png = child_stdout(out);
            png_size(&png).map(|(w, h)| (png, w, h))
        }
        Ok((status, _)) => Err(format!("child {status}")),
        Err(why) => Err(why),
    };
    let ms = started.elapsed().as_millis();
    match drawn {
        Ok((png, w, h)) => {
            log::debug!(target: "assets", "pdf first page drawn w={w} h={h} ms={ms}");
            Ok(Some(Asset {
                ext: "png",
                mime: "image/png",
                bytes: Cow::Owned(png),
                w,
                h,
            }))
        }
        Err(why) => {
            log::warn!(target: "assets", "pdf first page not drawn, reference only name={name:?} reason={why} ms={ms}");
            Ok(None)
        }
    }
}

/// 자기 실행 파일을 숨은 그리기 모드로. AppImage 안 라이브러리 경로가 필요한 자기 자신이라 환경을 넘기되
/// (`prepare_child` 는 이미 넣은 변수를 건드리지 않는다) AI 키 env 는 뺀다.
#[cfg(not(test))]
fn child_command() -> io::Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg(pdf_child::MODE_ARG).envs(std::env::vars_os());
    remove_ai_keys(&mut cmd);
    Ok(cmd)
}

fn remove_ai_keys(cmd: &mut Command) {
    for name in AI_KEY_ENVS {
        cmd.env_remove(name);
    }
}

#[cfg(not(test))]
fn child_stdout(out: Vec<u8>) -> Vec<u8> {
    out
}

#[cfg(test)]
use tests::{child_command, child_stdout};

/// `cmd` 를 자식으로 띄워 `input` 을 stdin 에 쓰고 stdout 을 상한까지 읽는다(stderr 는 버림).
/// 시간 초과·대기 실패면 `kill`(트리 끊기)하고, 출력 상한 초과·쓰기 실패와 함께 Err(이유).
fn run_child(
    mut cmd: Command,
    input: &[u8],
    timeout: Duration,
    kill: fn(&mut Child) -> io::Result<()>,
) -> Result<(ExitStatus, Vec<u8>), String> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    platform::prepare_child(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("child spawn {e}"))?;
    let (stdin, stdout, input) = (child.stdin.take(), child.stdout.take(), input.to_vec());
    // 파이프 스레드는 scope 로 묶지 않는다: 대기가 실패하면(kill 실패 포함) 합류하지 않고 떼어 두고, 파이프는
    // 자식이 끝날 때(늦어도 자식 자체 타이머) 닫혀 스레드도 끝난다.
    // 쓰기를 마치면 stdin 이 닫혀 자식이 끝을 안다. 자식이 먼저 죽으면 쓰기가 실패한다.
    let max = max_png_bytes();
    let writer = thread::spawn(move || stdin.map_or(Ok(()), |mut w| w.write_all(&input)));
    // 상한에서 멈추면 stdout 이 닫혀 자식의 쓰기가 실패하고 자식이 끝난다.
    let reader = thread::spawn(move || {
        let mut out = Vec::new();
        let read = stdout.map(|r| r.take(max as u64 + 1).read_to_end(&mut out));
        read.transpose().map(|_| out)
    });
    let status = wait_or_kill(&mut child, timeout, kill)?;
    let panicked = |_| "child pipe thread panicked".to_owned();
    let wrote = writer.join().map_err(panicked)?;
    let out = reader.join().map_err(panicked)?;
    let out = out.map_err(|e| format!("child stdout read {e}, {status}"))?;
    wrote.map_err(|e| format!("child stdin write {e}, {status}"))?;
    if out.len() > max {
        return Err(format!("child output over {max} bytes, {status}"));
    }
    Ok((status, out))
}

/// 자식이 끝나길 `timeout` 까지 기다린다. 넘거나 대기에 실패하면 프로세스 트리를 끊고 Err(이유).
fn wait_or_kill(
    child: &mut Child,
    timeout: Duration,
    kill: fn(&mut Child) -> io::Result<()>,
) -> Result<ExitStatus, String> {
    let started = Instant::now();
    let why = loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started.elapsed() < timeout => thread::sleep(POLL),
            Ok(None) => break format!("child timeout after {}ms", timeout.as_millis()),
            Err(e) => break format!("child wait {e}"),
        }
    };
    let killed = kill(child);
    Err(format!("{why}, kill={killed:?}"))
}

/// 자식이 준 PNG 를 다시 검사한다: PNG 시그니처, 0 없음, 한 변·면적 상한.
fn png_size(png: &[u8]) -> Result<(u32, u32), String> {
    let size = imagesize::blob_size(png).map_err(|e| format!("child output size {e}"))?;
    let (w, h) = (size.width, size.height);
    let max = pdf_child::max_side() as usize;
    let fits = w > 0 && h > 0 && w.max(h) <= max && (w * h) as f32 <= max_area_px();
    if !png.starts_with(PNG_SIG) || !fits {
        return Err(format!("child output not an allowed png w={w} h={h}"));
    }
    Ok((w as u32, h as u32))
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
