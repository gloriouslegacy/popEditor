// ai http: HTTPS 직접 호출(design/connect.md V-1·V-5). 네트워크는 client.rs·once.rs 만, 분류·방언 파일은 순수.
mod anthropic;
pub(super) mod auth_keys;
mod classify;
mod client;
#[cfg(test)]
pub(crate) mod fake_server;
mod gemini;
mod image;
pub(super) mod models;
mod once;
mod openai;
mod openrouter;
pub(super) mod run;
pub(crate) mod skill_fetch;
mod sse;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "ai::usage 의 Codex·OpenRouter 조회(F13)가 부름")
)]
pub(super) mod usage;
