use std::time::{Duration, Instant};

use super::*;

/// 바이트를 `size` 바이트씩 넣어 이벤트와 끝 모양을 모은다.
fn parse(body: &[u8], size: usize) -> Result<(Vec<SseEvent>, End), HttpFail> {
    let mut lines = Lines::default();
    let mut parser = Parser::default();
    let mut events = Vec::new();
    let mut on_line = |l: &[u8]| -> Result<(), HttpFail> {
        events.extend(parser.line(l)?);
        Ok(())
    };
    for chunk in body.chunks(size) {
        lines.push(chunk, &mut on_line)?;
    }
    lines.finish(&mut on_line)?;
    Ok((events, parser.finish()))
}

fn max() -> usize {
    popeditor_core::limits::get().sse_event_max_bytes
}

fn ev(event: &str, data: &str) -> SseEvent {
    SseEvent {
        event: event.to_owned(),
        data: data.to_owned(),
    }
}

#[test]
fn fields_multiline_data_comments_and_blank_line_end() {
    let body = b": hello\nevent: start\ndata: {\"a\":\ndata:1}\n\n\
data: only\n: mid comment\nid: 7\nretry: 10\nfoo\n\n\
event: ping\n\n\
data\ndata:  two spaces\n\n";
    let (events, end) = parse(body, body.len()).expect("parse");
    assert_eq!(
        events,
        [
            ev("start", "{\"a\":\n1}"),
            ev("", "only"),
            ev("", "\n two spaces"),
        ]
    );
    assert_eq!(end, End::Clean);
}

#[test]
fn crlf_and_lf_give_same_events_for_any_chunk_size() {
    let lf = "event: a\ndata: x\ndata: \u{d55c}\n\n: c\ndata: [DONE]\n\n";
    let crlf = lf.replace('\n', "\r\n");
    let want = parse(lf.as_bytes(), lf.len()).expect("lf");
    assert_eq!(want.0, [ev("a", "x\n\u{d55c}"), ev("", "[DONE]")]);
    for size in [1, 2, 3, 7, 64] {
        assert_eq!(parse(lf.as_bytes(), size).expect("lf"), want, "lf {size}");
        assert_eq!(
            parse(crlf.as_bytes(), size).expect("crlf"),
            want,
            "crlf {size}"
        );
    }
}

#[test]
fn stream_end_without_closing_blank_line_is_cut() {
    let cases: [(&[u8], usize, End); 5] = [
        (b"", 0, End::Clean),
        (b": only comment", 0, End::Clean),
        (b"data: a\n\n", 1, End::Clean),
        (b"data: a\n\ndata: b\n", 1, End::Cut),
        (b"data: a\n\nevent: x", 1, End::Cut),
    ];
    for (body, count, end) in cases {
        let (events, got) = parse(body, 1).expect("parse");
        assert_eq!(
            (events.len(), got),
            (count, end),
            "{:?}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn line_and_event_over_64kib_rejected() {
    let mut ok = b"data:".to_vec();
    ok.resize(max(), b'x');
    ok.extend_from_slice(b"\n\n");
    let (events, _) = parse(&ok, 4096).expect("at limit");
    assert_eq!(events[0].data.len(), max() - 5);

    let mut long_line = ok.clone();
    long_line.insert(10, b'x');
    assert_eq!(parse(&long_line, 4096), Err(HttpFail::TooLarge));

    let half = format!("data: {}\n", "y".repeat(max() / 2));
    let two_halves = format!("{half}{half}\n");
    assert_eq!(parse(two_halves.as_bytes(), 4096), Err(HttpFail::TooLarge));
}

/// 깨진 바이트 하나는 대체 문자 3바이트가 되므로, 상한은 바꾸기 전 원본 바이트로 센다.
#[test]
fn event_limit_counts_raw_bytes_not_replaced_text() {
    let mut ok = b"data:".to_vec();
    ok.resize(max(), 0xFF);
    ok.extend_from_slice(b"\n\n");
    let (events, _) = parse(&ok, 4096).expect("raw bytes at limit");
    assert_eq!(events, [ev("", &"\u{fffd}".repeat(max() - 5))]);

    let mut half = b"data:".to_vec();
    half.resize(5 + max() / 2, 0xFF);
    half.push(b'\n');
    let over = [&half[..], &half[..], b"\n"].concat();
    assert_eq!(parse(&over, 4096), Err(HttpFail::TooLarge));
}

#[test]
fn one_byte_chunks_do_not_rescan_pending_line() {
    // 이미 훑은 바이트를 다시 훑으면 64KiB 줄 하나에 약 2^31 번 비교가 든다.
    let mut line = vec![b'z'; max()];
    line.push(b'\n');
    let started = Instant::now();
    let mut lines = Lines::default();
    let mut seen = Vec::new();
    for b in line.chunks(1) {
        lines
            .push(b, &mut |l| {
                seen.push(l.len());
                Ok(())
            })
            .expect("push");
    }
    assert_eq!(seen, [max()]);
    assert!(lines.scanned == 0 && lines.buf.is_empty());
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn worst_case_1mib_of_64kib_lines_in_one_byte_chunks_under_1s() {
    let mut event = b"data:".to_vec();
    event.resize(max(), b'w');
    event.extend_from_slice(b"\r\n\r\n");
    let body = event.repeat((1 << 20) / event.len() + 1);
    let started = Instant::now();
    let (events, end) = parse(&body, 1).expect("parse");
    let took = started.elapsed();
    assert_eq!((events.len(), end), (body.len() / event.len(), End::Clean));
    assert!(took < Duration::from_secs(1), "{took:?}");
}
