# 세션 메모 (갱신 2026-12-09 11:15 · 커밋 git log -1 기준, 마지막 커밋들은 로컬)
## 끝낸 것 (최근)
- 새 디자인(docs/design/ui.md, prototype/ 6장 사용자 승인) 앱 적용: 토큰·Icon·왼쪽 메뉴·상태줄 배지·프리셋·AI 설정 창·홈(새 시안 만들기·작업 흐름)·빈 편집·출력 화면(T1.10, H25 navigate)
- Linux N1~N5 · 오류 코드 E_PROVIDER_UNUSABLE·E_KEY_READ·E_KEY_UNLOCK
- 단계 4: H4 · H5 · H12(기본 10종 초안) 검토 끝·푸시. 사용자 결정(로고 자리 크기·남는 사진·필수 문구 위치·키 삭제 확인)은 명세에 있음
## 진행 중 (사용 한도 95% 라 새 발주는 멈춤 — 13:30 에 풀림)
- 구현 끝·로컬 커밋·검토 전: h5_brand_r2(ab83edc) · h14_prompt(1d1b27c, 전체 테스트 429 통과). 13:30 뒤 reviewer 2건 + h14 security-reviewer → 푸시
## 다음에
- H15 → H16 → H18 → H10·H11 → H19·H20 → H21~H24·H26~H32 → H33(기본 10종 사용자 승인)·H34
- H15 주의: 스키마는 한 줄로 줄여 넘김(Windows .cmd) · 시안 수 상한 · `Cause` 에 KeyRead · `resolve` 와 `RunInput.auth` 에 같은 인증 방식 · 템플릿은 `fit_to` 뒤 넘김 · 요청 문서 256KiB 초과(`PromptTooLarge`)의 화면 오류 정하기 · PDF/.ai 첨부 전달 방법은 H10·H11
- 홈 최근 프로젝트(F10 화면과 함께, 작업 흐름 칸 너비도 맞춤) · `이 프리셋으로 시안 만들기` 는 H26 때 · 열린 프로젝트 삭제 때 닫는 방법은 F10 때
- 안내 파일: app/src-tauri/CLAUDE.md 에 `templates_*`·TemplateStore·`resources/templates/`, jobs 에 prompt_tests.rs·T5.4 · 단계 7 직전 N6~N8, Windows 에서 창 생성 시점 변경(N4) 확인
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage 실행 · KWallet 잠긴 채 검색 · Claude 무료 계정의 subscriptionType 값과 거부 문구(단계 7) · 실제 Tauri 창·키링 창에서 새 화면 확인 · codex 에 SVG 첨부
- 줄 수: error.rs 350(다음 코드 추가 전 테스트 분리)·settings/commands.rs 350·presets/store 488·fonts/store 496·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
