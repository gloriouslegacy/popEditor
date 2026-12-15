# 세션 메모 (갱신 2026-12-15 · 커밋 e0eaab0 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드·P17 로그인·로그아웃까지 · F13 화면·자동 조회·설정·링크·Claude·OpenRouter (이전 세션)
- 2026-12-15 F13 Codex 끝까지: cache.rs 를 규칙·연결 목록 파일로 나눔(092ccef) → CODEX_HOME 해석(fb7e70c) → 캐시·settings·화면 연결, `UsageRow.hidden`, 계정 지문 바뀌거나 없어지면 앞 값 버림, 생성 중엔 CLI 조회만 미룸(f69b135) → 생성·수정 성공 때 jobs 가 401 쉼 해제 + 화면 1회 조회(e0eaab0)
- 사용자 확정 2026-12-15: Codex 숨김 = `UsageRow.hidden` · CODEX_HOME 상대 경로 = 실행 폴더 기준(참고 앱 방식, 빈 값만 ~/.codex) · jobs → `UsageCache::resume` 직접 호출 허용
## F13 남은 순서
1. Antigravity(agy) 조회 — 발주 `usage_agy` 진행 중(가짜 CLI 만, 이 PC 에 agy·codex 없음)
2. 키링 잠금 해제 성공 때 `invalidate("openrouter")` · 로그인·키 교체 뒤 화면 즉시 재조회 → 설정 `사용량` 묶음(새 설정 창)
3. 안내 파일 전체 재작성: ai/usage(get_with·hidden·codex·agy·jobs 가 resume 호출)·jobs(→ ai::usage resume, events_tests)·settings·features/settings(refreshUsageOf)·generate·editor·ipc(UsageRow.hidden)·src-tauri·shell·prototype
## 열린 것
- 사용자 확인: 실제 Claude 값(`real_claude_usage` ignored 테스트 또는 앱 실행) · 클립보드 실기
- 배포 전 실측: `codex app-server` 가 사용자 MCP·hook 을 띄우는지, 로그인 거절 문구, auth.json 모양 · agy `-p` 브라우저 열림 · 설치 파일에 `docs/third-party-notices.md` 포함
- 작은 것: 화면 떠난 뒤 늦은 `edited` 는 1회 조회 안 함(생성과 다름, 낮음) · 수동 새로고침 중 refreshUsageOf 가 force 응답을 버림(낮음) · jobs 테스트 프리셋 JSON 4벌 · exec DEBUG 로그에 CLI 경로 · 창 최소 크기 tauri.conf.json 없음 · FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · install:codex 주소 [모름]
- 이후: P14 모델 조회 · P18~P22 · 화면 F1~F10 · P30 · P31 · 게이트 DENY 37(문턱 넘음) 감사 제안됨
- 주의: 커밋 전 `git diff --cached --stat`·외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 도 · 단계 끝마다 run-policy '보고하고 계속'
