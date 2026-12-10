// ai http image: 첨부 사본 → 긴 변 limits `attachmentImageMaxEdgePx` 축소(render `image_fit`) → base64 → 방언별 이미지 조각과 연결별 한도
// (connect.md V-8, spec F12). 원본 파일은 읽기만 한다.
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use popeditor_render::{image_fit, FitError, ImageKind};
use serde_json::{json, Value};

use crate::ai::run::{Attachment, ImageExt};

/// 회사 문서의 MB 는 10진으로 읽는다(2진보다 작아 한도를 넘지 않는 쪽). limits.json 의 연결 한도도 10진 바이트 값.
pub(super) const MB: usize = 1_000_000;
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 이미지 조각 모양. OpenAI 는 ChatGPT 연결도 같은 모양·한도다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Anthropic,
    OpenAi,
    Gemini,
}

enum Limit {
    PerImage(usize),
    /// 글과 이미지를 합친 요청 전체.
    Request(usize),
}

impl Shape {
    /// 한도 근거 docs/nav-drafts/s55-terms.md(이미지 상한).
    fn limit(self) -> Limit {
        let l = popeditor_core::limits::get();
        match self {
            Self::Anthropic => Limit::PerImage(l.anthropic_image_max_base64_bytes),
            Self::OpenAi => Limit::Request(l.openai_request_max_bytes),
            Self::Gemini => Limit::Request(l.gemini_request_max_bytes),
        }
    }

    // OpenAI `detail` 은 회사 문서의 기본값을 그대로 적는다 [추정 — P30 실제 확인].
    fn part(self, mime: &str, data: String) -> Value {
        match self {
            Self::Anthropic => json!({
                "type": "image",
                "source": { "type": "base64", "media_type": mime, "data": data },
            }),
            Self::OpenAi => json!({
                "type": "input_image",
                "image_url": format!("data:{mime};base64,{data}"),
                "detail": "auto",
            }),
            Self::Gemini => json!({ "inline_data": { "mime_type": mime, "data": data } }),
        }
    }
}

/// `file_name` 은 사용자가 고른 원래 이름(`Attachment::name`).
#[derive(Debug)]
pub(super) enum ImageError {
    /// 연결 한도·첨부 크기 상한 초과(E_FILE_SIZE `<파일명>: <상한>MB 를 넘습니다`).
    TooLarge { file_name: String, limit_mb: usize },
    /// 이미지 본문으로 보내지 않는 형식(SVG — 글 설명으로 대체).
    Unsupported { file_name: String },
    Read {
        file_name: String,
        source: io::Error,
    },
    /// 픽셀 상한 초과(TooManyPixels)·깨진 파일.
    Fit { file_name: String, source: FitError },
}

/// 첨부마다 줄인 사본을 base64 조각으로 만든다. `text_bytes` 는 이미지 조각 없이 직렬화한 요청 본문 바이트 수,
/// 요청 전체 한도는 거기에 조각마다 직렬화 길이(쉼표 포함)를 더한 실제 본문 크기로 본다.
pub(super) fn parts<'a>(
    shape: Shape,
    attachments: impl IntoIterator<Item = &'a Attachment>,
    text_bytes: usize,
) -> Result<Vec<Value>, ImageError> {
    let mut total = text_bytes;
    let mut out = Vec::new();
    for a in attachments {
        let file_name = a.name.clone();
        let (mime, data) = encode(a, &file_name)?;
        // base64 는 JSON 이스케이프가 없어 조각 직렬화 길이 = data 를 비운 조각 길이 + data 길이.
        let frame = shape.part(mime, String::new()).to_string().len() + 1;
        total = total.saturating_add(data.len() + frame);
        let (size, limit) = match shape.limit() {
            Limit::PerImage(max) => (data.len(), max),
            Limit::Request(max) => (total, max),
        };
        if size > limit {
            return Err(ImageError::TooLarge {
                file_name,
                limit_mb: limit / MB,
            });
        }
        out.push(shape.part(mime, data));
    }
    log::debug!(target: "ai", "http images ready shape={shape:?} count={} bytes={total}", out.len());
    Ok(out)
}

fn encode(a: &Attachment, file_name: &str) -> Result<(&'static str, String), ImageError> {
    let file_name = file_name.to_owned();
    let kind = match a.ext {
        ImageExt::Png => ImageKind::Png,
        ImageExt::Jpg => ImageKind::Jpeg,
        ImageExt::Svg => return Err(ImageError::Unsupported { file_name }),
    };
    let bytes = read(&a.source, &file_name)?;
    let l = popeditor_core::limits::get();
    let edge = l.attachment_image_max_edge_px;
    let (fitted, kind) = image_fit(&bytes, kind, edge, l.attachment_image_max_pixels)
        .map_err(|source| ImageError::Fit { file_name, source })?;
    let mime = match kind {
        ImageKind::Png => "image/png",
        ImageKind::Jpeg => "image/jpeg",
    };
    Ok((mime, base64(&fitted)))
}

/// 첨부 상한(limits `attachmentImageMaxBytes`)보다 1바이트 더까지만 읽어 넘는지 본다.
fn read(path: &Path, file_name: &str) -> Result<Vec<u8>, ImageError> {
    let max = popeditor_core::limits::get().attachment_image_max_bytes;
    let (mut bytes, file_name) = (Vec::new(), file_name.to_owned());
    let cap = (max as u64).saturating_add(1);
    let opened = File::open(path).and_then(|f| {
        if !f.metadata()?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
        }
        f.take(cap).read_to_end(&mut bytes)
    });
    if let Err(source) = opened {
        return Err(ImageError::Read { file_name, source });
    }
    if bytes.len() > max {
        return Err(ImageError::TooLarge {
            file_name,
            limit_mb: max / MB,
        });
    }
    Ok(bytes)
}

/// 표준 알파벳·`=` 패딩(RFC 4648 §4).
fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        for i in 0..4 {
            let c = BASE64[((n >> (18 - 6 * i)) & 63) as usize];
            out.push(if i <= chunk.len() { char::from(c) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
