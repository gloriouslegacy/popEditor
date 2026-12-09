# 세션 메모 (갱신 2026-12-09 · 커밋 git log -1 기준, origin 푸시 완료)
## 끝낸 것 (최근)
- 새 디자인: docs/design/ui.md 확정, prototype/ 6장 사용자 승인. 홈·메뉴 접기·배지·빈 편집 화면을 명세 공통·F1·F2·F10 에 반영
- 앱 적용: 색·글꼴 토큰과 Icon(8a02147)
- Linux(v0.1.0 에 AppImage 포함): N1 키링 저장 · N1b platform(키 상태·잠금 풀기) · N2 외부 프로그램 환경 정리(35fe7f6)
- 사용자 결정 2026-12-09: Claude 무료 계정은 빨강·사용 불가 · 소개 문구는 "제공자마다 다름" · Claude 계정 로그인은 지금 구조로 출시(이용 조건의 애매함을 알린 뒤) · 키링 라이브러리 약한 난수 수용 · 다음 버전에 Grok CLI 만 추가(API 직접 연결 안 함). 근거 docs/design/ai-cli.md
## 진행 중 (발주)
- n1b_judge(키 상태·무료 Claude 판정, 순수 함수) · ui_side(왼쪽 메뉴·접기) · spec_ui2(명세 높음 4건 재검토)
## 다음에
- N1b 나머지: 잠금 풀기 명령·시작 때 한 번 묻기·E_KEY_READ·E_PROVIDER_UNUSABLE·DTO 잠김 값(security-reviewer 대상). cred_unlock 의 PermissionDenied 도 잠김 유지로 처리, 키링 없는 PC 의 반복 WARN 정리
- 화면: 상태줄 배지(제공자 3개) → AI 설정 창(소개 두 줄·키 등록 펼침·잠김 N1c·N5 문구) → 프리셋(BrandKit .swatch 크기 함께) → 홈
- N3 GTK 치명 대화상자 → N4 로그 폴더 실패
- 이어서 단계 4: H4 core ai_wire·from_ai → H5 → H12 → H14 → H15 → H16 → H18 → H10·H11 → H19·H20 → 화면 H21~H32 → H33·H34
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage 실행(N7 전) · KWallet 잠긴 채 검색 · Claude 무료 계정의 subscriptionType 값과 거부 문구(단계 7)
- 줄 수 초과(인라인 테스트 분리 후보): presets/store 488·fonts/store 496·settings/store 409·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
