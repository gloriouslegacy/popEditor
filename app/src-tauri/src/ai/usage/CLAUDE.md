# app/src-tauri/src/ai/usage — AI 사용량 조회 (ai 하위)
역할: 연결 4종(claude·codex·agy·openrouter)의 사용률·초기화 시각을 읽어 공통 값으로 바꾸고 메모리에 캐시한다. 회사 사용량 출력 모양이나 조회 주기·값 버림 규칙이 바뀔 때 수정된다
설계: 명세 F13(값·예외·가정 칸이 원천) · docs/design/connect.md V-1(사용량 조회 줄)·공개 명령 표(`settings_usage`) · docs/design/ai-cli.md(agy usage json)
공개 진입점(ai 밖): settings 명령이 `UsageCache::{new, get_with(id, force, cli) → (Usage, 미룸), invalidate, discard, cancel_all}`·`Usage{…, hidden}` · jobs 가 `UsageCache::resume(id)`(생성·수정 성공 직전 401 쉼 해제, 2026-12-15 사용자 확정)
의존
- 나가는 것: ai 의 `exec`·`discover`·`workdir`(CLI 조회)·`http::client`(HTTPS 조회)·`keys`(OpenRouter) · redact · chrono · popeditor_core::limits
- 금지: tauri·storage·settings·jobs 참조, `#[cfg]`(OS 분기, `cfg(test)` 는 허용), reqwest 직접 사용, CLI 파일 쓰기, 토큰 갱신·저장, redirect 따라가기, 공식 CLI 인 척하는 User-Agent

| 파일 | 역할 |
|---|---|
| mod.rs | 공통 값(창·사용 %·`Failure` — Outdated·ModelRan 포함)·`percent` 자르기 |
| cache.rs · cache_rules.rs · cache_sources.rs · cache_fakes.rs | 연결마다 동시 1건·취소·늦은 결과 버림(`Landing`)·미룸 / 옛 값 시간·실패 쉼·`switch_account`(지문 다르면 Some→None 포함 앞 값 버림)·ModelRan 값 버림 / 연결 목록 `all()`·`codex_with`(토큰 → NeedsAppServer 면 app-server, API 키 로그인은 숨김)·`cli()`(불허면 미룸) / 테스트용 가짜 |
| claude.rs | 공식 CLI `claude -p "/usage" …` 만. Claude 토큰 파일·Anthropic 사용량 주소 금지 |
| codex.rs · codex_server.rs | `auth.json` 접근 토큰·계정 ID 두 칸만(CODEX_HOME: 빈 값 → ~/.codex, 상대 → 실행 폴더 기준 절대화) → `wham/usage` 한 주소, 계정 지문(해시 u64) 반환 / 공식 `codex app-server` 줄 JSON, 같은 절대 CODEX_HOME 을 env 로 |
| agy.rs | `--version` 문턱(1.5.22 `usage --output-format json`(2026-12-16 실측, 기본 출력은 탭 표)·1.1.11 `-p /usage`·그 밖 Outdated), Gemini 묶음 남은 비율 변환, 모델 실행 흔적이면 앱 끌 때까지 조회 중지 |
| openrouter.rs | `GET /api/v1/key` 오늘 무료 요청 쓴 수/한도 |
| *_tests.rs | 흐름별 테스트(cache_tests 451줄 — 새 캐시 테스트는 cache_codex_tests·cache_value_tests 에) |

규칙
- 해석은 순수 함수(출력 글자 → 값)로 두고 실행과 나눈다. 필요한 칸이 없으면 실패, 퍼센트는 유한한 수만 0~100 으로 자름
- 토큰은 읽자마자 redact 등록, 조회가 끝나면 해제·버림. 계정 ID 원문은 캐시에 두지 않고 지문만
- 로그는 연결·결과 종류·걸린 시간만. 출력 원문·해석 오류 문구·계정·경로 금지
- 값은 메모리에만. 조회가 끝나면(실패·마감·취소·앱 종료 포함) 띄운 프로세스 0개
테스트: `cargo test -p popeditor ai::usage` — 가짜 CLI·가짜 서버만(T13.2~T13.8·T13.11). 실제 계정 조회는 `#[ignore]` 테스트(`POPEDITOR_REAL_CLI=claude|codex|agy`)로 두고 사용자가 돌린다
