# 세션 메모 (갱신 2026-12-10 · 커밋 4ba1222 + K1_r2 기준)
## 끝낸 것
- 단계 5.5 방언 4종(P8~P11)·P12·P15 링크·P13a~e 첨부 이미지 실제 전송(SVG 글 설명·E_IMAGE_PIXELS '4천만'·손상 첨부 재시도 숨김, 판정 `ImageExt::inline` 하나)·P16 CLI 로그인 세션·로그아웃(r2~r5, 콜백 락 밖) 커밋 완료
- 클립보드 첨부(F5 T5.14, 사용자 확정): K1 백엔드 `assets_paste`(arboard 3.7, BSL-1.0 승인) · K1_r2 보안 보강(줄 상한·UNC 거부·5초 시간 제한·동시 1건) · K2 화면 버튼·Ctrl+V 포커스 규칙(+r2 체크박스) · F5 명세 확정: 정책
- docs/issue(lessons·agent-issue) 커밋, scratchpad 작업 트리 삭제
## 열린 것
- 클립보드 실기 확인(사용자): Linux 데스크톱·Wayland 에서 `cargo test -p popeditor --lib -- --ignored clipboard_real --nocapture`, 실제 앱 웹뷰에서 입력칸 밖 Ctrl+V 가 paste 로 오는지 [모름](안 오면 keydown 보조), Windows UNC·클립보드는 단계 7
- 클립보드 남은 일: O_NOFOLLOW 경합 · 확장자 판정 두 곳(mod.rs·clipboard.rs) · pixels_text 테스트 error_tests 로 · ai/CLAUDE.md run.rs 줄의 pixels_text 는 이제 error 소속(안내 낡음) · F5 상태 '클립보드 미완료' → 실기 뒤 완료
- P16 남은 한계: 자식 정상 종료 시 손자 정리 · 로그인 주소 경로 접두(P30) · codex 허용 호스트 [모름] · 콜백 안 cancel 직후 앱 종료(P17 확인)
- 기존: FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · settings direct/auto 가 runnable 미확인 · openrouter 'API 키 없음' 문구(P19) · 상태→원인 표 두 곳(P14) · install:codex 주소 [모름] · FontList warn 테스트 가끔 실패
## 다음에
1. P17 로그인 명령·링크 명령·종료 정리(ai/auth 콜백 규칙 따름) · P14 모델 조회 · P18~P22 OpenRouter·ChatGPT 로그인·토큰 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·이름 0건 검사 · `app/.vitest/` 커밋 금지 · 단계 끝마다 run-policy '보고하고 계속'
