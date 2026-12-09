# 세션 메모 (갱신 2026-12-09 · 커밋 git log -1 기준)
## 끝낸 것 (최근)
- 새 디자인(docs/design/ui.md, prototype/ 6장 사용자 승인) 앱 적용: 토큰·Icon·왼쪽 메뉴·상태줄 배지·프리셋 화면 전체·AI 설정 창(키 등록 펼침·잠금 풀기·키 삭제 확인·포커스 가두기)
- Linux: N1·N1b(키링·잠금 풀기)·N1c(화면)·N2(환경 정리)·N3(GTK 오류 창)·N4(로그 폴더 실패, 메인 창은 setup 끝에서 생성)·N5(문구)
- 오류 코드 E_PROVIDER_UNUSABLE·E_KEY_READ·E_KEY_UNLOCK(a4b28a5)
- 사용자 결정 2026-12-09: Claude 무료 계정은 빨강·사용 불가 · Claude 계정 로그인은 지금 구조로 출시 · 키링 라이브러리 약한 난수 수용 · 다음 버전에 Grok CLI 만 추가(근거 docs/design/ai-cli.md) · 잠금 풀기 실패 문구 · 키 삭제는 한 번 확인
## 진행 중 (발주)
- codes_review·codes_sec(커밋 b234cfa·a4b28a5 검토, 끝나면 푸시) · ui_nav(H25 화면 전환·T1.10) · h4_wire(core ai_wire·from_ai)
## 다음에
- 홈 화면 features/home(새 시안 만들기·작업 흐름. 최근 프로젝트는 F10 화면과 함께) → 단계 4: H5 → H12 → H14 → H15 → H16 → H18 → H10·H11 → H19·H20 → H21~H24·H26~H32 → H33·H34
- 목업의 `이 프리셋으로 시안 만들기` 는 시안 생성 화면(H26) 때. jobs generate 때 `Cause` 에 KeyRead 추가, `ai::run` 에 같은 인증 방식 전달
- 단계 7 직전 N6~N8, Windows 에서 창 생성 시점 변경(N4) 확인
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage 실행(N7 전) · KWallet 잠긴 채 검색 · Claude 무료 계정의 subscriptionType 값과 거부 문구(단계 7) · 실제 Tauri 창·키링 창에서 새 화면 확인
- 줄 수: error.rs 350(다음 코드 추가 전 테스트 분리)·settings/commands.rs 350·presets/store 488·fonts/store 496·settings/store 409·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
