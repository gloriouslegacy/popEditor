# 세션 메모 (갱신 2026-12-15 · 커밋 d916d55 기준)
## 끝낸 것
- 단계 5.5 백엔드 P1~P25 · 화면 F1~F10 · P30 자동 부분(1e67f69) · P31 문서(36a9160) · 실측 순서 문서 docs/guides/p30-real-check.md
- 단계 5.5 끝 구조 점검 docs/nav-drafts/s55-review.md + 사용자 결정 4개(§9, 2026-12-15): 오류 params 는 키·id 만(5.5b 첫 발주) · 옛 칸 지금 제거 · 비밀 env 한 목록 · 5.6 전 settings `chip/` 분리. 계정 종류(S-5)는 CLI 실측 뒤 다시 묻기
- 정리 완료: S-2(login_slot 분리·CLI 로그인 실패 카드 L_AI_LOGIN_FAILED) · S-6(redact::SECRET_ENVS, PDF 자식 17개) · S-1(옛 rows·badge·defaultProvider 화면·백엔드·ipc 모두 삭제, c72dc09~d916d55)
## 지금 도는 것
- S-4a connText.ts(연결·상태 글자 키 도우미 한 곳) · S-1e ProviderSpec 죽은 칸·ai `allow(dead_code)` 정리
## 다음에
1. S-4b ModelPick 하나로(KeyCard·SubCard CliPick·FreeCard) → S-4c 모델 짧은 이름표 `ChoiceDto.shorts`(카탈로그 모델만) → 칩 표시
2. S-7 features/settings `chip/` 분리(5.6 전) · 그다음 5.5b 명세 F 인터뷰(문구 키 누락 검사·날짜/숫자·폰트·AI 지시문 언어, S-3 params 키화가 첫 발주 — ai/run.rs 347줄 먼저 나눔)
3. P30 실제 확인: 사용자 복귀 뒤 p30-real-check.md 대로(앱 재시작 먼저). 끝나면 데이터 폴더 키 형식 문자열 개수만 검사 → s55 P30 완료·로드맵 5.5 상태
## 열린 것
- 칩 `연결됨 · <종류>` 계정 종류 칸(S-5) · Switch 두 벌 · settings_login 명령 자체 Err 때 카드 문구 · login_slot 내부 칸 pub(super) 4곳
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 실제 화면 · 게이트 DENY 감사 제안
- 단계 7 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows·`[::1]` · WebKitGTK prefers-color-scheme·spellcheck 사전
- 작은 것: E_SAVE 문구 경로 노출 · 설정 창 veil 클릭 닫기 없음 · client.rs 348/350 · 가짜 CLI /tmp 권한 · 키 노출 시험 assert 실패 때 정리 누락(Drop 가드)
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · AiOverview 칸 추가 땐 makeOverview · 동시 발주 땐 바꾼 파일만 rustfmt
