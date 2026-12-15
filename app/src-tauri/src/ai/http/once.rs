// ai http once: 재시도·상태 분류 없는 요청 한 번. 연결 표의 호스트 대신 호출자가 정한 정확한 주소 하나만 보낸다.
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderValue, RETRY_AFTER};
use reqwest::{Method, Url};

use super::classify::HttpFail;
use super::client::{guard, is_fake_server, log_attempt, network, prepare, read_body, Timing};
use super::sse::Sink;

/// 취소 플래그·마감 확인 조건(client 의 시도와 공통).
#[derive(Clone, Copy)]
pub(super) struct Wait<'a> {
    pub cancel: &'a AtomicBool,
    pub tick: Duration,
    pub end: Instant,
}

pub(super) struct OnceRequest<'a> {
    /// 측정 줄의 `conn=` 값.
    pub log_id: &'static str,
    pub method: Method,
    pub url: &'a str,
    /// 키·토큰 헤더 값은 호출자가 먼저 redact 에 등록한다.
    pub headers: &'a [(&'static str, String)],
    pub body: Option<&'a [u8]>,
    /// 성공 응답 본문 상한(바이트). 넘으면 TooLarge.
    pub limit: usize,
    pub deadline: Duration,
    pub cancel: &'a AtomicBool,
    pub timing: Timing,
}

/// `once` 의 응답. 성공이 아니면 본문은 읽지 않아 비어 있다.
#[derive(Default)]
pub(super) struct Once {
    pub status: u16,
    pub retry_after: Option<HeaderValue>,
    pub body: Vec<u8>,
}

/// `only` 와 똑같은 주소만 보낸다(다르면 Blocked).
pub(super) fn once(req: &OnceRequest, only: &str) -> Result<Once, HttpFail> {
    let url = Url::parse(req.url).map_err(|_| HttpFail::Blocked)?;
    if req.url != only && !is_fake_server(&url) {
        return Err(HttpFail::Blocked);
    }
    let (rt, client) = prepare(&req.timing)?;
    let started = Instant::now();
    let w = Wait {
        cancel: req.cancel,
        tick: req.timing.tick,
        end: started + req.deadline,
    };
    let mut out = Once::default();
    let result = rt.block_on(async {
        let resp = send_once(&client, &req.method, &url, req.headers, req.body, w).await?;
        out.status = resp.status().as_u16();
        out.retry_after = resp.headers().get(RETRY_AFTER).cloned();
        if resp.status().is_success() {
            let sink: Sink = &mut |c| {
                out.body.extend_from_slice(c);
                Ok(())
            };
            let read = read_body(w, resp, req.limit, sink).await;
            read.map_err(|(_, fail)| fail)?;
        }
        Ok(())
    });
    let status = (out.status != 0).then_some(out.status);
    let ok = result.is_ok() && (200..300).contains(&out.status);
    log_attempt(req.log_id, status, started, 0, out.body.len(), "-", ok);
    result.map(|()| out)
}

pub(super) async fn send_once(
    client: &reqwest::Client,
    method: &Method,
    url: &Url,
    headers: &[(&'static str, String)],
    body: Option<&[u8]>,
    w: Wait<'_>,
) -> Result<reqwest::Response, HttpFail> {
    let mut builder = client.request(method.clone(), url.clone());
    // 키 헤더가 Debug 출력·HTTP/2 헤더 압축 표에 남지 않게 값은 모두 민감으로 둔다.
    for (name, value) in headers {
        let mut value = HeaderValue::from_str(value).map_err(|_| HttpFail::Network {
            cause: format!("invalid header value name={name}"),
        })?;
        value.set_sensitive(true);
        builder = builder.header(*name, value);
    }
    if let Some(body) = body {
        builder = builder.body(body.to_vec());
    }
    guard(w, builder.send()).await?.map_err(network)
}
