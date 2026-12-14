// ai auth: 로그인·토큰(design/connect.md V-4·V-6·V-7). ai 와 settings 명령 경계에서 쓴다, 안내 파일 ai/auth/CLAUDE.md.
#![cfg_attr(not(test), expect(dead_code, reason = "로그인 세션은 P17b 가 부름"))]
pub(crate) mod cli_login;
pub(crate) mod cli_logout;
mod cli_plan;
