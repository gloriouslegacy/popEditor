# 세션 메모 (갱신 2026-12-14 · 커밋 75f6093 기준)
## 끝낸 것
- 단계 5.5 방언 4종(P8~P11)·P12·P13 첨부 이미지·P15 링크·P16 로그인 세션·클립보드 첨부 · **P17 로그인·로그아웃·링크 명령, 종료 정리**(a~c)
- **F13 사용량 조회**(명세 확정·목업 `prototype/usage-bar.html` 2026-12-14 사용자 승인): Claude 조회 · 캐시(get·invalidate·discard·resume·cancel_all) · 화면 계산 view.ts · 표시 설정 저장 커밋됨
## F13 확정 사항 (되돌리지 않음)
- Claude 는 공식 CLI `/usage` 로만(토큰 안 읽음, 서버 직접 조회 안 함). Codex 만 저장된 토큰으로 정확한 주소 하나. 공식 CLI 인 척하는 User-Agent 금지
- 생성·로그인 중에는 CLI 조회를 미룸(`deferred`), 화면이 10초마다 다시 물음
## 진행 중 (이름 = 진행 로그·대장)
- usage_bar 하단 표시(스테이징, 검토 중) · usage_http HTTPS 전송(미커밋, 코드·보안 검토 중) · usage_cmd `settings_usage` 명령 · usage_store 화면 저장소 · usage_codex Codex 토큰 조회
## F13 남은 순서
1. 상태줄 연결(`shell/StatusBar`) → Codex 캐시 연결·`codex app-server` 대체 → OpenRouter → Antigravity → 끔·로그아웃·키 교체에 discard/invalidate 연결 → 링크 3종(`usage:<연결>`) → 설정 `사용량` 묶음
2. 안내 파일 갱신: settings(로그인·사용량 명령, 옛 `.corrupt` + 정상 파일 테스트 1건 추가)·src-tauri 명령 목록·ai/usage·ai/http·features/settings·ipc·prototype · MIT 로고 고지 파일 · connect.md V-7 재확인 대기 최대 약 22초
## 열린 것
- 실제 값 확인(사용자): `real_claude_usage` ignored 테스트 · 클립보드 실기 · agy `-p /model` 브라우저 열림·생성 인자 [추정, 배포 전]
- 종료 순간 상태 재확인 CLI 약 10초 남을 수 있음 · cache_tests.rs 497줄·client.rs 349줄(다음에 늘리면 분할) · FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · 상태→원인 표 두 곳(P14) · install:codex 주소 [모름]
- 이후: P14 모델 조회 · P18~P22 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·외부 앱 이름 0건 검사 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 키 목록도
