// assets::pdf_child: 숨은 PDF 그리기 모드(render.md R6). 앱 실행 파일이 `MODE_ARG` 하나로 다시 실행되면 `main` 첫 줄에서
// 여기로 갈라진다. stdin 의 PDF 첫 페이지를 hayro 로(실패하면 pdfium 대비책으로) 그려 PNG 를 stdout 에 쓰고 끝난다. 데이터 폴더·네트워크·창·로그를
// 쓰지 않는다. 결과는 종료 코드로만: 0 = PNG · EXIT_BROKEN = 못 읽음(E_FILE_BROKEN) · 그 밖 = 참고만.

use std::io::{self, Read, Write};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

use super::{pdfium, MIB};
use crate::platform;

/// hayro 가 못 그린 PDF 를 다시 그리는 대비책. None = 라이브러리 없음·못 그림.
pub(super) type Fallback = fn(&[u8]) -> Option<Vec<u8>>;

/// 앱이 자식에게 주는 유일한 인자.
pub(super) const MODE_ARG: &str = "--popeditor-pdf-draw";
/// PDF·.ai 입력 상한(명세 F5). 부모(mod)가 먼저, 자식이 다시 검사한다.
// shortcut: limits.json 에 첨부 크기 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
pub(super) const MAX_INPUT: usize = 50 * MIB;
/// 출력 면적 상한(R6 메인 결정).
// shortcut: limits.json 에 면적 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
pub(super) const MAX_AREA_PX: f32 = 4096.0 * 4096.0;
/// stdout 상한: 면적 상한의 RGBA 원시 크기 + 1MiB(압축이 안 되는 PNG 도 이 안에 든다).
pub(super) const MAX_PNG_BYTES: usize = 4096 * 4096 * 4 + MIB;
/// 흔한 종료 코드(1·2·3 abort·101 panic)와 겹치지 않게 고른 값.
pub(super) const EXIT_BROKEN: i32 = 65;
const EXIT_NOT_DRAWN: i32 = 66;
const LIMITS_JSON: &str = include_str!("../../../shared/limits.json");
/// 자식 스스로의 수명 상한(메인 결정): 부모의 20초 kill 보다 길게, 부모가 먼저 죽어도 고아로 남지 않게.
const SELF_TIMEOUT: Duration = Duration::from_secs(25);
/// 자식 메모리 상한(메인 결정). 넘으면 할당 실패로 자식만 죽고 부모는 참고만.
// shortcut: limits.json 에 자식 메모리 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
pub(super) const MAX_MEMORY: usize = 2048 * MIB;

/// 인자가 정확히 `MODE_ARG` 하나면 그리기 모드로 돌고 종료 코드를, 아니면 None(보통 앱 시작).
pub fn child_main() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let child = args.next()? == MODE_ARG && args.next().is_none();
    child.then(|| match guard(SELF_TIMEOUT) {
        Ok(()) => serve(io::stdin().lock(), io::stdout().lock(), pdfium::draw),
        Err(_) => EXIT_NOT_DRAWN,
    })
}

/// 자기 자신에게 상한을 건다: `after` 뒤 스스로 끝나는 타이머 + 메모리 `MAX_MEMORY`. 못 걸면 Err(그리지 않음).
pub(super) fn guard(after: Duration) -> io::Result<()> {
    thread::Builder::new().spawn(move || {
        thread::sleep(after);
        std::process::exit(EXIT_NOT_DRAWN)
    })?;
    platform::limit_own_memory(MAX_MEMORY)
}

/// 입력 상한을 다시 검사하고 첫 페이지를 그려 PNG 를 `out` 에 쓴다. hayro 가 실패할 때만 `fallback` 을 부르고, 그것도
/// None 이면 hayro 의 종료 코드를 돌려준다(실패면 `out` 에 쓰지 않음).
pub(super) fn serve(input: impl Read, mut out: impl Write, fallback: Fallback) -> i32 {
    let mut bytes = Vec::new();
    let read = input.take(MAX_INPUT as u64 + 1).read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > MAX_INPUT {
        return EXIT_NOT_DRAWN;
    }
    let bytes = Arc::new(bytes);
    match draw(Arc::clone(&bytes)).or_else(|code| fallback(&bytes).ok_or(code)) {
        Ok(png) => match out.write_all(&png).and_then(|()| out.flush()) {
            Ok(()) => 0,
            Err(_) => EXIT_NOT_DRAWN,
        },
        Err(code) => code,
    }
}

/// 첫 페이지를 원래 크기(1pt = 1px)로, 한 변·면적 상한을 넘으면 줄여 흰 바탕 PNG 로.
fn draw(bytes: Arc<Vec<u8>>) -> Result<Vec<u8>, i32> {
    let pdf = Pdf::new(bytes).map_err(|_| EXIT_BROKEN)?;
    let page = pdf.pages().first();
    let page = page.ok_or(EXIT_BROKEN)?;
    let (w, h) = page.render_dimensions();
    let s = scale(w, h);
    let settings = PixmapSettings {
        x_scale: s,
        y_scale: s,
        bg_color: WHITE,
    };
    let cache = RenderCache::new();
    let interp = InterpreterSettings::default();
    let pixmap = render(page, &cache, &interp, &RenderSettings::default(), &settings);
    if pixmap.width() == 0 || pixmap.height() == 0 {
        return Err(EXIT_NOT_DRAWN);
    }
    pixmap.into_png().map_err(|_| EXIT_NOT_DRAWN)
}

/// 줄임 배율(≤ 1): 긴 변 ≤ 캔버스 상한, 면적 ≤ `MAX_AREA_PX`. hayro 는 픽셀 크기를 내림하므로 상한을 넘지 않는다.
pub(super) fn scale(w: f32, h: f32) -> f32 {
    let side = max_side() / w.max(h);
    let area = (MAX_AREA_PX / (w * h)).sqrt();
    side.min(area).min(1.0)
}

/// 출력 한 변 상한 = limits.json `presetSizeMaxPx`(캔버스 상한).
pub(super) fn max_side() -> f32 {
    let limits: serde_json::Value =
        serde_json::from_str(LIMITS_JSON).expect("embedded limits.json parses");
    limits["presetSizeMaxPx"]
        .as_f64()
        .expect("limits.json presetSizeMaxPx is a number") as f32
}
