# 세션 메모 (갱신 2026-12-17 · v0.2.0 공개 완료)
## 끝낸 것
- v0.2.0 공개: https://github.com/gloriouslegacy/popEditor/releases/tag/v0.2.0 · release.yml 49987809567 성공(verify·windows·linux·publish·피드 확인) · 자산 6개(setup.exe·sig·AppImage·sig·latest.json·가이드 zip)
- 커밋 7d134e0(F18~F22 화면·검토 수정·키보드 시험·가이드·노트) · f0fd946(버전 0.2.0) · 태그 v0.2.0
- 검사: cargo fmt·clippy 0·test 1522 / typecheck·lint 0·npm test 2295 / test:scripts 75 / guide:check·guide:browser 432 / 외부 앱 이름 0
## 다음
- 실사용 피드백 대기. 다음 판 후보: 목업만의 새 기능(2026-12-17 사용자 확정 — 다음 판 후보로) · Mac 빌드(사용자 "다음 릴리스때 고려") · 아래 열린 것
## 메인 결정 (2026-12-17)
- 굵게는 400·700 둘 다 있는 패밀리만 · 대화 줄은 화면 메모리(떠나면 비움) · "취소 중" 표시 없음 · 좁은 창 줄임표는 T21.6 잘림 아님 · 키 있는 카드도 주 버튼 `API 키 등록`(목업대로) · L_AI_KEY_INTRO·L_AI_FREE_INTRO 앞 문장만
## 열린 것 (낮음, 받아들임)
- 삭제한 폰트 대체 [모름] · 실제 WebView 키보드·포커스 미확인 · 출력 크기 줄 한 줄 · 스킬 단추 위치 · 편집기 대화 스크롤이 AiPanel 구조에 기댐 · 키 삭제 실패에도 확인 줄 닫힘 · setDefault(null) 미사용 · focusTrap CSS 숨김 못 거름
- HTTP 강도 실서버 [모름 P30] · model_tests.rs 499줄 · platform/mod.rs 349줄 · PropsPanel.tsx 322줄
## 주의
- 루트 node_modules/(vitest 캐시)·app/.vitest/ 커밋 금지 · 커밋 전 외부 앱 이름 0건(scratchpad names.txt)
