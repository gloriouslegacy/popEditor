# 세션 메모 (갱신 2026-12-10 · 커밋 P6b 마무리 기준)
## 끝낸 것
- P6b auth 제거 완료(8e7f577·3c5f431·3b7cf02 + 마무리 커밋): authOverride·retryKey·setAuth·AuthMode·AuthKind·'API 키로 재시도' 삭제, jobs 선택 = 연결 id·board, 키 명령 = 키 연결 id 만, 설정 키링 조회 8→5회. 분할안 docs/nav-drafts/s55-p6b-split.md, s55-structure §6 P6·P23 완료 표시
- 사용자 확정(F12 과도기 줄): L_SUB_* 9개 · 옛 claude·codex 키 칸 → anthropic·openai(화면 상수 KEY_CONN, F6 에서 지움) · KeyRead·RunErrorKind::Key 는 P8 까지 expect 로 남김 · P8 전 HTTP 연결 직접 선택은 '아직 지원하지 않음'
- 검사: Rust 691·TS 1121 통과. 안내 파일 7개(jobs·ai·settings·src-tauri·ipc·features/settings·generate) 재작성
## 열린 것
- FailPanel `SETTINGS_CODES` 에 E_LOGIN 없음(F6 은 설정 열기 붙임) — 명세 불일치, 별도 발주
- ai/keys.rs provider_error 예시 "claude"(키 연결 id 로) · select_tests 이름 t5_11_named_key_connection… 이 지금 동작과 안 맞음 · overview.rs Lamp 주석 낡은 단계 표기 · PROVIDERS.image_input 이 conn 표와 겹침
- P7b 보안 낮음: 허용 URL 포트 검사 · 키 헤더 set_sensitive · 오류 첫 줄 제어 문자 제거
- 게이트 self_protect 글롭 오탐 약 12건 → docs/issue/agent-issue.md(미추적), fable 쪽 규칙 수정 대상
## 다음에
1. P8 SSE+Anthropic(stream_lines 줄 64KiB 상한·청크 재스캔 제곱 시간 고침, error.rs E_NETWORK·E_AI_BUSY expect 지움, 시도마다 180초) + jobs/select.rs `runs` 제한·NOT_SUPPORTED_YET 문구 삭제·키 없음/잠김 단언 복구 + P24 잔여(T6.1 E_NETWORK·E_AI_BUSY, T7.9)
2. P9~P11 방언 · P13 이미지 본문 · P14 모델 조회(set_model 오류 field id→provider) · P15 open_url · P16 CLI 로그인(ai/auth/CLAUDE.md 먼저) · 화면 F1~F10 · P30 · P31
- 정할 것: 키·무료 연결 점 색 · dto models 짧은 이름·general·noticeSeen·loginBusy 시점 · Gemini generateContent vs Interactions(P10 전)
- 주의: 커밋 전 `git diff --cached --stat`·이름 0건 검사 · `app/.vitest/` 는 테스트 리포트 찌꺼기(커밋 금지)
