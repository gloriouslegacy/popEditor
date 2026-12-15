// ai http: HTTPS 직접 호출(design/connect.md V-1·V-5). 네트워크는 client.rs 만, 분류·방언 파일은 순수.
mod anthropic;
pub(super) mod auth_keys;
#[cfg_attr(not(test), expect(dead_code, reason = "P20c 에서 씀"))]
pub(super) mod auth_tokens;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "app_error 는 부르는 곳 없음 — P21 에서 쓸지 정함")
)]
mod classify;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Reply.status 는 P21 에서 쓸지 정함")
)]
mod client;
#[cfg(test)]
pub(crate) mod fake_server;
mod gemini;
mod image;
pub(super) mod models;
mod openai;
mod openrouter;
pub(super) mod run;
mod sse;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai::usage 의 Codex·OpenRouter 조회(F13)가 부름")
)]
pub(super) mod usage;
