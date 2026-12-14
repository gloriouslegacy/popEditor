# app/src-tauri/src/ai/usage — AI 사용량 조회 (ai 하위)
역할: 연결 4종(claude·codex·agy·openrouter)의 사용률·초기화 시각을 읽어 공통 값으로 바꾸고 메모리에 캐시한다. 회사 사용량 출력 모양이나 조회 주기가 바뀔 때 수정된다
설계: 명세 F13(값·예외·가정 칸이 원천) · docs/design/connect.md V-1(사용량 조회 줄)·공개 명령 표(`settings_usage`)
공개 진입점(ai 밖에서는 settings 명령만): 공통 값(창·사용 %·초기화 시각·계정 종류·실패 종류)·연결별 조회·캐시
의존
- 나가는 것: ai 의 `exec`·`discover`·`workdir`(CLI 조회)·`http::client`(HTTPS 조회)·`keys`(OpenRouter) · redact · chrono · popeditor_core::limits
- 금지: tauri·storage·settings·jobs 참조, `#[cfg]`(OS 분기), reqwest 직접 사용, CLI 파일 쓰기, 토큰 갱신·저장, redirect 따라가기, 공식 CLI 인 척하는 User-Agent

규칙
- Claude 는 공식 CLI `claude -p "/usage" …` 로만. Claude 토큰 파일을 읽거나 Anthropic 사용량 주소를 부르지 않는다(2026-12-14 사용자 확정)
- Codex 만 `auth.json` 의 접근 토큰·계정 ID 두 칸을 읽어 `https://chatgpt.com/backend-api/wham/usage` 한 주소로 보낸다. 읽자마자 redact 등록, 조회가 끝나면 해제·버림. 다른 칸(갱신 토큰 등)은 읽지 않는다
- 해석은 순수 함수(출력 글자 → 값)로 두고 실행과 나눈다. 필요한 칸이 없으면 실패, 퍼센트는 유한한 수만 0~100 으로 자름
- 로그는 연결·결과 종류·걸린 시간만. 출력 원문·해석 오류 문구·계정·경로 금지
- 값은 메모리에만. 조회가 끝나면(실패·마감·취소·앱 종료 포함) 띄운 프로세스 0개
테스트: `cargo test -p popeditor ai::usage` — 가짜 CLI·가짜 서버만(T13.2~T13.8). 실제 계정 조회는 `#[ignore]` 테스트로 두고 사용자가 돌린다
