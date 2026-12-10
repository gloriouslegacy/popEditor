# 세션 메모 (갱신 2026-12-10 · 단계 5.5 구현 중, 세션 마무리)
## 끝낸 것 (검토 통과·푸시, 최신 9a8d115)
- 명세 F12 확정·설계 docs/design/connect.md(V-1~V-10)·발주 분할 docs/nav-drafts/s55-structure.md §6(38건)·사전 확인 docs/nav-drafts/s55-terms.md
- 구현 완료: F2 상단 탭 줄 · P2 · P3 연결 8종 표·catalog.json · P7a E_NETWORK·E_AI_BUSY · P12 image_fit · P4 상태 9종·자동·재시도 대상 · P5 settings v2·v1 이전·.bak · P6a 화면 값 v2(conns·connBadge, 옛 rows·badge 유지)·set_order 4개·settings_set_enabled·set_model 8종 · P7b HTTPS 클라이언트(client·classify·fake_server) · 문구 L_CONN_<ID>(_FULL) 16개
- 검사: Rust 695·TS 1123 통과
## 결정 (2026-12-10)
- 사용자: 설계 결정 8건 권장대로 · 이미지 보낼 때만 축소 · claude 로그인은 앱 카드 안 · codex 미설치(P30·단계 7)
- 메인: 호출부 없는 새 항목은 `cfg_attr(not(test), expect(dead_code, reason=…))` 만 · 앞 순위 확인 중이면 배지 확인 중 · 사진 메타데이터 항상 제거 · IJG 고지는 오픈소스 고지에 · rustls(ring) 직접 의존·tokio macros 없이 timeout 루프 · Blocked → E_NETWORK, TooLarge → E_BAD_RESPONSE · 리다이렉트 안 따라감
## 다음 (순서)
1. P6b auth 제거: Prefs.auth·set_auth·jobs 변환·keys 옛 id 대응 + 검토 중간 지적(delete_key("anthropic") 가 auth 안 되돌림)·build 키링 중복 조회 해소 · set_enabled 오류 field `provider` 를 `id` 로 맞출지
2. P8 SSE+Anthropic(stream_lines 줄 64KiB 상한·청크 재스캔 제곱 시간 고침, error.rs E_NETWORK·E_AI_BUSY expect 지움, 시도마다 180초 deadline) → P9~P11 방언 · P13 이미지 본문 · P14 모델 조회·모델별 강도(model.rs shortcut) · P15 open_url · P16 CLI 로그인(ai/auth/CLAUDE.md 먼저 메인이 씀, 초안 s55-structure §9) · 화면 F1~F10 · P30 통합 · P31 문서
- P7b 보안 낮음(나중): 허용 URL 포트 검사 · 키 헤더 set_sensitive · 오류 첫 줄 제어 문자 제거
- 정할 것: 키·무료 연결 점 색(지금 null) · dto 에 models 짧은 이름·general·chatgpt.noticeSeen·loginBusy 언제 넣을지(화면 발주 때) · Gemini generateContent vs Interactions(P10 전) · L_SUB_* 9개(화면 발주)
- 사소: ReapplyDialog null · Modal z-index · 경과 초 멈춤 · 안전 여백 배지 · E_FILE_SIZE 내부 경로 · 4MiB 경계 테스트 · edit_tests 494줄 · KNOWN_KEY_ENVS 이름 · 칸 CSS 두 벌 · provider.test 분리 · generateDraft 래퍼 · run.rs/classify.rs UNKNOWN_DETAIL 중복
## 주의
- 커밋 전 `git diff --cached --stat` 확인 · 이름 0건 검사 · 동시 발주에 같은 파일(ai/mod.rs 등) 겹치지 않게
