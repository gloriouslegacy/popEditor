# 세션 메모 (갱신 2026-12-14 · 커밋 7c9e079 + P16_r6~r8 기준)
## 끝낸 것
- 단계 5.5 방언 4종(P8~P11)·P12·P15 링크·P13a~e 첨부 이미지·P16 CLI 로그인 세션·로그아웃(r2~r5) · 클립보드 첨부 K1·K1_r2·K2 커밋 완료
- AI 로그인 검토(2026-12-14, 메모 docs/local/ref-login.md): P16_r6 주소 추출·codex 호스트 · P16_r7 로그인 만료·한도 문구 · P16_r8 CLI 실행 격리(기록 안 남김, claude 실측 2회 성공) · connect.md V-4(늦은 응답·동시 401)·V-7(끝마다 재확인·동시 하나) 보강
- 사용자 승인으로 옛 `popeditor-ai-*` 대화 기록 폴더 29개 휴지통으로 이동
## 열린 것
- **사용량 조회 추가(2026-12-14 사용자 요청)**: 세 결정 답 대기 — 범위(권장 Claude+OpenRouter 먼저)·시점(권장 버튼)·API 키(권장 링크만). 답 → F12 명세 → spec-reviewer → 발주. claude 는 `claude -p "/usage"`(토큰 0, 실측), OpenRouter 는 `GET /api/v1/key`, CLI 토큰 읽기는 약관상 금지
- agy `-p /model` 이 로그아웃 상태에서 앱 켤 때마다 브라우저를 열 수 있음 [추정] · agy 생성 인자 깨짐 가능 [추정] — 배포 전 필수 확인
- 클립보드 실기 확인(사용자): `cargo test -p popeditor --lib -- --ignored clipboard_real --nocapture`, 웹뷰에서 입력칸 밖 Ctrl+V [모름], Windows 는 단계 7. 남은 일: O_NOFOLLOW 경합 · 확장자 판정 두 곳 · pixels_text 테스트 자리 · F5 상태
- P16 한계: 손자 정리 · 주소 경로 접두·codex 호스트 실제 확인·로그아웃 없이 claude 계정 바꾸기(P30)
- 기존: FailPanel SETTINGS_CODES 에 E_LOGIN 없음 · settings direct/auto 가 runnable 미확인 · openrouter 'API 키 없음' 문구(P19) · 상태→원인 표 두 곳·HTTP 오류 본문 첫 줄만 보임(P14) · install:codex 주소 [모름] · FontList warn 테스트 가끔 실패
## 다음에
1. P17 로그인 명령·링크 명령·종료 정리 + `ai/status.rs` 캐시 건너뛴 재확인(V-7) · P14 모델 조회 · P18~P22 · 화면 F1~F10 · P30 · P31
- 주의: 커밋 전 `git diff --cached --stat`·이름 0건 검사 · `app/.vitest/` 커밋 금지 · 단계 끝마다 run-policy '보고하고 계속'
