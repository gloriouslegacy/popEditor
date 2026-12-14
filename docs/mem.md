# 세션 메모 (갱신 2026-12-14 세션 종료 · 화면 커밋 4b9aed1 + OpenRouter 연결 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드 첨부·P17 로그인·로그아웃 명령까지
- **F13 사용량 조회**(명세 확정·목업 2026-12-14 사용자 승인): 하단 상태줄·팝업·자동 조회·표시 설정 저장·링크 3종·`settings_usage` 명령 · Claude(`/usage`)와 OpenRouter 는 화면까지 이어짐 · Codex 토큰 조회·app-server 대체 조회는 코드만 있고 캐시에 안 이어짐 · 로그인·로그아웃·끔 때 값 버리기
- 확정: Claude 는 공식 CLI `/usage` 로만. Codex 만 저장된 토큰으로 정확한 주소 하나. 공식 CLI 인 척하는 User-Agent 금지. 생성 중 조회와 겹침은 받아들임(connect.md)
## F13 남은 순서
1. Codex 연결: cache 에 codex::fetch → NeedsAppServer 면 codex_server::fetch, NotSubscription 이면 숨김 · app-server 일 때만 생성 중 미룸 · 생성 성공·재로그인 뒤 `resume` · 계정 바뀌면 값 버림 · `CODEX_HOME` 이 상대 경로·빈 값이면 NeedsAppServer
2. Antigravity(agy) 조회(가짜 CLI 로만, 이 PC 에 agy·codex 없음) · 키링 잠금 해제 성공 때 `invalidate("openrouter")` · 로그인·키 교체 뒤 화면 즉시 재조회 함수 → 설정 `사용량` 묶음(새 설정 창)
3. 안내 파일(전체 재작성): settings·src-tauri(명령·toml·Exit)·ai(links·cli_busy)·ai/usage·features/settings·shell·ipc·prototype · connect.md V-7 재확인 대기 최대 약 22초
## 열린 것
- 사용자 확인: 앱에서 실제 Claude 값(`real_claude_usage` ignored 테스트 또는 앱 실행) · 클립보드 실기
- 배포 전 실측: `codex app-server` 가 사용자 MCP·hook 을 띄우는지, 로그인 거절 문구, auth.json 모양 · agy `-p` 브라우저 열림 · 설치 파일에 `docs/third-party-notices.md` 포함
- 작은 것: exec DEBUG 로그에 CLI 경로 · client.rs 349줄(늘리기 전 분할) · 창 최소 크기(1024×700)가 tauri.conf.json 에 없음 · 말줄임된 저장 오류 전체를 볼 방법 없음 · FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · 상태→원인 표 두 곳(P14) · install:codex 주소 [모름]
- 이후: P14 모델 조회 · P18~P22 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 도 · 단계 끝마다 run-policy '보고하고 계속'
