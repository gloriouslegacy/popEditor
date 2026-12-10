// ai http sse: 바이트 → 줄 → SSE 이벤트(순수, connect.md V-5). 방언별 끝 이벤트 판정은 방언 파일 몫.
use popeditor_core::limits;

use super::classify::HttpFail;

/// 바이트·줄을 받는 쪽. Err 면 읽기를 멈춘다.
pub(super) type Sink<'a> = &'a mut dyn FnMut(&[u8]) -> Result<(), HttpFail>;

/// `\n` 줄 나누기(끝 `\r` 제거). 이미 훑은 위치를 기억해 청크가 1바이트씩 와도 선형이다.
#[derive(Default)]
pub(super) struct Lines {
    buf: Vec<u8>,
    scanned: usize,
}

impl Lines {
    pub(super) fn push(&mut self, chunk: &[u8], on_line: Sink) -> Result<(), HttpFail> {
        self.buf.extend_from_slice(chunk);
        let mut start = 0;
        while let Some(i) = self.buf[self.scanned..].iter().position(|&b| b == b'\n') {
            let end = self.scanned + i;
            on_line(line(&self.buf[start..end])?)?;
            start = end + 1;
            self.scanned = start;
        }
        self.buf.drain(..start);
        self.scanned = self.buf.len();
        line(&self.buf).map(|_| ())
    }

    /// 줄바꿈 없이 끝난 마지막 줄도 넘긴다.
    pub(super) fn finish(self, on_line: Sink) -> Result<(), HttpFail> {
        if self.buf.is_empty() {
            return Ok(());
        }
        on_line(line(&self.buf)?)
    }
}

/// 줄 하나가 `sse_event_max_bytes` 를 넘으면 TooLarge(→ E_BAD_RESPONSE).
fn line(raw: &[u8]) -> Result<&[u8], HttpFail> {
    let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
    if raw.len() > limits::get().sse_event_max_bytes {
        Err(HttpFail::TooLarge)
    } else {
        Ok(raw)
    }
}

/// `event:` 가 없으면 빈 문자열. data 여러 줄은 `\n` 으로 잇는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SseEvent {
    pub event: String,
    pub data: String,
}

/// 스트림이 끝난 모양.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// 마지막 필드 뒤에 빈 줄이 왔다(또는 필드가 하나도 없었다).
    Clean,
    /// 빈 줄 없이 끝나 모으던 이벤트를 버렸다.
    Cut,
}

/// 원본 바이트로 모은다. 상한을 대체 문자로 바꾸기 전 바이트로 세기 위해서다(깨진 1바이트 → 3바이트).
#[derive(Default)]
pub(super) struct Parser {
    event: Vec<u8>,
    data: Option<Vec<u8>>,
    open: bool,
}

/// SSE 는 UTF-8 로 읽고 깨진 바이트는 대체 문자로 바꾼다(SSE 규칙).
fn text(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).into_owned()
}

impl Parser {
    /// 줄 하나를 먹고, 빈 줄이면 모은 이벤트를 내보낸다. data 줄이 없던 이벤트는 내보내지 않는다(SSE 규칙).
    pub(super) fn line(&mut self, line: &[u8]) -> Result<Option<SseEvent>, HttpFail> {
        if line.is_empty() {
            let event = text(&std::mem::take(&mut self.event));
            self.open = false;
            return Ok(self.data.take().map(|data| SseEvent {
                event,
                data: text(&data),
            }));
        }
        if line[0] == b':' {
            return Ok(None);
        }
        self.open = true;
        let (name, value) = match line.iter().position(|&b| b == b':') {
            Some(i) => (&line[..i], &line[i + 1..]),
            None => (line, &b""[..]),
        };
        let value = value.strip_prefix(b" ").unwrap_or(value);
        match name {
            b"event" => value.clone_into(&mut self.event),
            b"data" => match &mut self.data {
                Some(data) => {
                    data.push(b'\n');
                    data.extend_from_slice(value);
                }
                None => self.data = Some(value.to_vec()),
            },
            _ => {}
        }
        let size = self.event.len() + self.data.as_ref().map_or(0, Vec::len);
        if size > limits::get().sse_event_max_bytes {
            return Err(HttpFail::TooLarge);
        }
        Ok(None)
    }

    pub(super) fn finish(self) -> End {
        if self.open {
            End::Cut
        } else {
            End::Clean
        }
    }
}

#[cfg(test)]
#[path = "sse_tests.rs"]
mod tests;
