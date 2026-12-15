// ai auth: 로그인·토큰(design/connect.md V-4·V-6·V-7). ai 와 settings 명령 경계에서 쓴다, 안내 파일 ai/auth/CLAUDE.md.
pub(crate) mod cli_login;
pub(crate) mod cli_logout;
mod cli_plan;
#[cfg_attr(not(test), expect(dead_code, reason = "P20c 에서 씀"))]
mod jwt;
#[cfg_attr(not(test), expect(dead_code, reason = "P20 에서 씀"))]
mod loopback;
pub(crate) mod openrouter;
#[cfg_attr(not(test), expect(dead_code, reason = "P20 에서 씀"))]
mod pkce;
