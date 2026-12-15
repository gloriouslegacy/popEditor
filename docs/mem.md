# 세션 메모 (갱신 2026-12-15 · 커밋 a4938a2 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드·P17 로그인·로그아웃까지 · F13 화면·자동 조회·Claude·OpenRouter (이전 세션)
- 2026-12-15 F13 백엔드·화면 4연결 모두: cache 분할(092ccef) → CODEX_HOME(fb7e70c) → Codex 연결·`UsageRow.hidden`·계정 지문 값 버림·CLI 조회만 미룸(f69b135) → 생성·수정 성공 때 401 쉼 해제 + 화면 1회 조회(e0eaab0) → agy 조회(793e37e) → 설정 `사용량` 묶음·키링 해제 때 OpenRouter 재조회·상태 변화 뒤 즉시 재조회(a4938a2) · 안내 파일 7곳 재작성
- 사용자 확정 2026-12-15: Codex 숨김 = `UsageRow.hidden` · CODEX_HOME 상대 경로 = 실행 폴더 기준(빈 값만 ~/.codex) · jobs → `UsageCache::resume` 직접 호출
## 다음에
1. F13 완료 판정: T13.1~T13.14 대응 테스트 확인(runner) → 명세 F13 상태 `완료`·로드맵 상태 칸 → 사용자 확인 항목(실제 Claude 값 ±1%p) 안내
2. 남은 안내 파일: shell(상태줄 사용량 묶음)·prototype·ai(links·cli_busy) 동기화
3. 이후: P14 모델 조회 · P18~P22(P19 OpenRouter 토큰 저장·삭제 때 `usage.discard("openrouter")`) · 화면 F1~F10 · P30 · P31
## 열린 것
- 사용자 확인: 실제 Claude 값(`real_claude_usage` ignored 테스트 또는 앱 실행) · 클립보드 실기 · 설정 `사용량` 묶음 실제 앱 화면(스크린샷은 손 HTML 로만)
- 배포 전·단계 7 실측: `codex app-server` 가 사용자 MCP·hook 을 띄우는지·auth.json 모양 · agy 출력 칸([추정] gemini 묶음·window 5h/weekly·reset_time·턴 수 칸 — 턴 수는 응답 전체에서 찾아 같은 이름이면 조회 영구 중지 위험, 경로 좁히기)·`-p` 브라우저 열림·`--output-format json` 필요 여부 · 설치 파일에 `docs/third-party-notices.md`
- 작은 것: 화면 떠난 뒤 늦은 `edited` 는 1회 조회 안 함 · 수동 새로고침 중 refreshUsageOf 가 force 응답 버림 · 계정 바뀐 미룸 경로에서 앞 hidden 잠깐 남음 · jobs 테스트 프리셋 JSON 4벌 · 창 최소 크기 tauri.conf.json 없음 · FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · install:codex 주소 [모름] · 게이트 DENY 37 감사 제안됨
- 주의: 커밋 전 `git diff --cached --stat`·외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 도 · 단계 끝마다 run-policy '보고하고 계속'
