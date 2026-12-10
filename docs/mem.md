# 세션 메모 (갱신 2026-12-10 · 커밋 7e24727 기준)
## 끝낸 것
- P6b auth 제거 완료(8e7f577·3c5f431·3b7cf02·1e2cff8). F12 과도기 줄 사용자 확정, 방언별 해제로 갱신(메인 결정)
- P8 완료: P8a SSE 파서·줄 64KiB(fb8cc82, 상한 limits.json `sseEventMaxBytes`·원본 바이트) · P8b Anthropic 방언·`http::run`(방언 확인 → 키 읽기 → 요청, 키 헤더 sensitive, 허용 URL 포트 443 만) · P8c jobs 실행 대상 = `ai::run::runnable`(방언 판정 단일 원천 `http::run::supported`) · E_NETWORK·E_AI_BUSY 원인(7e24727). Rust 710 통과, 검토·보안 높음 0
- 안내 파일 ai·ai/http·jobs 재작성. 충돌 1건(p8b 발주 오류) agent-issue·lessons 기록
## 진행 중
- P9 OpenAI Responses 방언(openai 만 supported, chatgpt 는 P21 뒤) · P24 잔여 T7.9 백엔드 몫 확인
## 열린 것
- 임시(shortcut): HTTP 강도 미전송·max_tokens 32000·기본 모델 = 목록 첫 모델·첨부 미전송 → P13·P14
- 상태 → 원인 표 두 곳(classify::app_error·http/run.rs cause) → P14 에서 합칠지 · 1MiB 초과도 BadEnvelope 라 jobs 1회 재요청(낭비 가능, 제안만)
- FailPanel `SETTINGS_CODES` 에 E_LOGIN 없음(F6) · ai/keys.rs provider_error 예시 "claude" · overview.rs Lamp 주석 낡음 · PROVIDERS.image_input 겹침 · 오류 첫 줄 제어 문자 제거(P7b 낮음) · 서버 error.message 화면 detail 은 텍스트로만 그리는지 화면 발주 때 확인
- docs/issue/(lessons·agent-issue) 미추적 — 커밋 여부 미정 · 게이트 self_protect 글롭 오탐
## 다음에
1. P10 Gemini(generateContent vs Interactions 먼저 정함) · P11 OpenRouter · P13 이미지 본문 · P14 모델 조회(set_model 오류 field id→provider) · P15 open_url · P16 CLI 로그인(ai/auth/CLAUDE.md 먼저) · P20~P22 ChatGPT 로그인·토큰 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·이름 0건 검사 · `app/.vitest/` 커밋 금지 · 단계 끝마다 run-policy 다시 보고 '보고하고 계속'
