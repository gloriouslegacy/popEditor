// ai http: HTTPS 직접 호출(design/connect.md V-1·V-5). 네트워크는 client.rs 만, 분류·방언 파일은 순수.
#[cfg_attr(not(test), expect(dead_code, reason = "P8 이 호출"))]
mod classify;
#[cfg_attr(not(test), expect(dead_code, reason = "P8 이 호출"))]
mod client;
#[cfg(test)]
pub(crate) mod fake_server;
#[cfg_attr(not(test), expect(dead_code, reason = "P8b 가 부름"))]
mod sse;
