# 세션 메모 (갱신 2026-12-09 11:10 · 커밋 git log -1 기준, origin 푸시 완료)
## 끝낸 것 (최근)
- 새 디자인(docs/design/ui.md, prototype/ 6장 사용자 승인) 앱 적용: 토큰·Icon·왼쪽 메뉴·상태줄 배지·프리셋·AI 설정 창·홈(새 시안 만들기·작업 흐름)·빈 편집·출력 화면(T1.10, H25 navigate)
- Linux N1~N5 · 오류 코드 E_PROVIDER_UNUSABLE·E_KEY_READ·E_KEY_UNLOCK
- 단계 4: H4(ai_wire·from_ai, path d 허용 글자) · H5(brand·conform·from_design·fit_to) · H12(템플릿 저장소·기본 10종 초안). 모두 검토 끝
- 사용자 결정 2026-12-09(명세에 있음): 로고 자리 = 미리보기 크기 · 남는 첨부 사진은 안 씀 · 키 삭제 한 번 확인 · Claude 무료 계정 사용 불가 · 다음 버전에 Grok CLI 만
## 진행 중 (발주, 사용 한도 95% 라 새 발주는 멈춤 — 13:30 에 풀림)
- h14_prompt(jobs/prompt.rs·mod.rs, T5.4) · h5_brand_r2(로고 자리 크기, templates/store.rs 를 core from_design 으로, 기본 10종 통합 테스트). 끝났으면 작업 트리를 보고 cargo 전체 검사 → reviewer(h14 는 security-reviewer 도) → 커밋·푸시, 중간에 끊겼으면 ref §3-2
## 다음에
- H15 → H16 → H18 → H10·H11 → H19·H20 → H21~H24·H26~H32 → H33(기본 10종 사용자 승인)·H34
- H15 주의: 스키마는 한 줄로 줄여 넘김(Windows .cmd) · 시안 수 상한 · `Cause` 에 KeyRead · `resolve` 와 `RunInput.auth` 에 같은 인증 방식
- 홈 최근 프로젝트(F10 화면과 함께, 작업 흐름 칸 너비도 맞춤) · `이 프리셋으로 시안 만들기` 는 H26 때 · 열린 프로젝트 삭제 때 닫는 방법은 F10 때
- app/src-tauri/CLAUDE.md 에 `templates_*`·TemplateStore·`resources/templates/` 추가 · 단계 7 직전 N6~N8, Windows 에서 창 생성 시점 변경(N4) 확인
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage 실행 · KWallet 잠긴 채 검색 · Claude 무료 계정의 subscriptionType 값과 거부 문구(단계 7) · 실제 Tauri 창·키링 창에서 새 화면 확인
- 줄 수: error.rs 350(다음 코드 추가 전 테스트 분리)·settings/commands.rs 350·presets/store 488·fonts/store 496·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
