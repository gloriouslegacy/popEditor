# 세션 메모 (갱신 2026-12-15 · 커밋 3b0a5e3 기준)
## 끝낸 것
- 단계 5.5 백엔드 P1~P25 · 화면 F1~F10 · P30 자동 부분(1e67f69) · P31 문서(36a9160) · 실측 순서 문서 docs/guides/p30-real-check.md
- 단계 5.5 끝 구조 점검 docs/nav-drafts/s55-review.md + 사용자 결정 4개(§9) — 정리 S-1·S-2·S-4a~c·S-6·S-7 완료(c72dc09~4ae503c), ai/run.rs 를 run.rs+run_error.rs 로 나눔(3b0a5e3, S-3 준비)
- 5.5b 명세 F14(화면 언어 한국어·English) 작성 — 사용자 답 3회(키 누락·언어 설정·날짜·AI 지시문·영어 문구·대화 기록·글꼴·저장 기본 글·수정 언어) 반영, spec-reviewer 1차 높음 4 반영(미커밋)
## 지금 도는 것
- F14 spec-reviewer 재검토(progress_analyze_spec_f14b) → 통과면 사용자 확인 받고 커밋
## 다음에
1. F14 발주 분할: architect 분할안(모듈별 params 키화 → ui.md en 용어표 → en 파일+T14.1 → 언어 상태·설정 칸 → 날짜·숫자 도우미 → 지시문 문장 → 저장 기본 글). S-3 params 키화가 첫 발주(ai/run_error.rs 부터)
2. P30 실제 확인: 사용자 복귀 뒤 p30-real-check.md 대로(앱 재시작 먼저). 끝나면 데이터 폴더 키 형식 문자열 개수만 검사 → s55 P30 완료·로드맵 5.5 상태
## 열린 것
- 칩 계정 종류 칸(S-5, CLI 실측 뒤 묻기) · StatusRow/ProviderSpec image_input 겹침 · TS `shorts` 필수화 · effortKey 시험 얕음 · login_slot pub(super) · settings_login Err 카드 문구 · usage/ 의 `L_CONN_*` 자체 조립 · ConnPopover `L_CONN_TAG_*` 조립 · platform/mod.rs allow(dead_code)
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 실제 화면 · 게이트 DENY 감사 제안
- 단계 7 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows·`[::1]` · WebKitGTK prefers-color-scheme·spellcheck 사전
- 작은 것: E_SAVE 문구 경로 노출 · 설정 창 veil 클릭 닫기 없음 · client.rs 348/350 · 가짜 CLI /tmp 권한 · 키 노출 시험 Drop 가드
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · AiOverview 칸 추가 땐 makeOverview · 동시 발주 땐 바꾼 파일만 rustfmt
