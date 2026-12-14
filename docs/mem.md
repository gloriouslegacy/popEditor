# 세션 메모 (갱신 2026-12-14 15:30 · 커밋 fe00b6e + Codex 대체 조회 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드 첨부·P17 로그인·로그아웃 명령까지
- **F13 사용량 조회**(명세 확정·목업 2026-12-14 사용자 승인) 커밋됨: Claude `/usage` 조회 · 캐시 · 표시 설정 저장 · HTTPS 전송 · `settings_usage` 명령 · 하단 묶음·팝업 컴포넌트 · 링크 3종 · Codex 토큰 조회·app-server 대체 조회 · OpenRouter 조회 · 로그인·로그아웃·끔 때 값 버리기
- 확정: Claude 는 공식 CLI `/usage` 로만. Codex 만 저장된 토큰으로 정확한 주소 하나. 공식 CLI 인 척하는 User-Agent 금지. 생성 중 조회와 겹침은 받아들임(connect.md)
## 미커밋·진행 중 (작업 트리)
- **화면 묶음**(검토 끝, 자리 수정 usage_wire_r2 뒤 함께 커밋): usageStore·UsageStatus·AppFrame·StatusBar·ipc/settings·aiStore·테스트 모의값·Usage.module.css·UsageBar. r2 = 폭 1024 에서 저장·업데이트 문구가 칩보다 먼저. 화면 재촬영은 scratchpad `usage_wire_work/run.py`
- **usage_connect**: OpenRouter 를 캐시·응답(used·limit·plan·keyLocked)에 연결, 조회 뒤 설정 재확인 → 반환되면 reviewer + security-reviewer
## F13 남은 순서
1. Codex 연결: cache 에 codex::fetch → NeedsAppServer 면 codex_server::fetch, NotSubscription 이면 숨김 · app-server 일 때만 생성 중 미룸 · 생성 성공·재로그인 뒤 `resume` · 계정 바뀌면 값 버림 · `CODEX_HOME` 이 상대 경로·빈 값이면 NeedsAppServer
2. Antigravity(agy) 조회(가짜 CLI 로만, 이 PC 에 agy·codex 없음) → 로그인·키 교체 뒤 화면 즉시 재조회 함수 → 설정 `사용량` 묶음(새 설정 창)
3. 안내 파일: settings·src-tauri(명령·toml·Exit)·ai(links·cli_busy)·ai/usage·features/settings·shell·ipc·prototype · connect.md V-7 재확인 대기 최대 약 22초
## 열린 것
- 배포 전 실측: `codex app-server` 가 사용자 MCP·hook 을 띄우는지, 로그인 거절 문구, auth.json 모양 · agy `-p` 브라우저 열림 · 설치 파일에 `docs/third-party-notices.md` 포함 · 실제 값은 `real_claude_usage` ignored 테스트(사용자)
- 작은 것: exec DEBUG 로그에 CLI 경로 · cache_tests.rs·client.rs 는 늘리기 전 분할 · 창 최소 크기(1024×700)가 tauri.conf.json 에 없음 · FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · 상태→원인 표 두 곳(P14) · install:codex 주소 [모름]
- 이후: P14 모델 조회 · P18~P22 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 도 · 단계 끝마다 run-policy '보고하고 계속'
