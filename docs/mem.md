# 세션 메모 (갱신 2026-12-10 · 단계 5.5 구현 중)
## 끝낸 것 (검토 통과·푸시, 최신 ddb14dd)
- 명세 F12 확정(검토 2회)·설계 docs/design/connect.md(V-1~V-10)·발주 분할 docs/nav-drafts/s55-structure.md §6(38건)·사전 확인 결과 docs/nav-drafts/s55-terms.md
- 구현 완료: F2 상단 탭 줄(TopNav)·사이드바 흔적 정리 · P2 status 테스트 분리 · P3 연결 8종 표·catalog.json · P7a E_NETWORK·E_AI_BUSY · P12 image_fit(2048·4천만 픽셀·EXIF 방향·메타데이터 허용 목록 제거) · P4 상태 9종·자동·재시도 대상 · P5 settings v2·v1 이전·.bak
- 안내 파일: shell·ui·ai·ai/http(새)·settings·render 다시 씀
## 결정 (2026-12-10)
- 사용자: 설계 결정 8건 권장대로(OpenRouter 목록 2000·4MiB, 키 목록 같은 계열만, SVG 글 대체, ID 토큰 서명 검증, 키링 잠김 = 확인 못 함+잠금 풀기, 다른 계정 = 로그아웃→로그인, 스킬 절 5.5 숨김, Windows 실측 단계 7) · 이미지 보낼 때만 축소 · claude 로그인은 앱 카드 안(주소 열기·복사·코드 붙여넣기) · codex 미설치(P30·단계 7)
- 메인: 호출부 없는 새 항목은 `cfg_attr(not(test), expect(dead_code, reason=…))` 만 허용 · 앞 순위 확인 중이면 배지 확인 중 · 사진 메타데이터 항상 제거(HTTP 연결) · jpeg-encoder IJG 고지는 오픈소스 고지에
## 진행 중
- P6a 설정 DTO v2·순서·쓰지 않기 / P7b HTTP 클라이언트 핵심(reqwest·가짜 서버)
## 다음
- P6b auth 제거(Prefs.auth·set_auth·jobs 변환·keys 옛 id 대응) → P8 SSE+Anthropic → P9~P11 방언 · P13 이미지 본문(limits.json attachmentImageMaxPixels 4천만) · P15 open_url · P16 CLI 로그인(ai/auth/CLAUDE.md 먼저 메인이 씀) · 화면 F1~F10 · P30 통합 · P31 문서
- 문구 키 필요: L_CONN_<ID>(_FULL) 16개 · L_SUB_* 9개(화면 발주에서)
- Gemini generateContent vs Interactions API 는 P10 전에 결정
- 사소: ReapplyDialog null · Modal z-index · 경과 초 멈춤 · 안전 여백 배지 · E_FILE_SIZE 내부 경로 · 4MiB 경계 테스트 · edit_tests 494줄 · KNOWN_KEY_ENVS 이름 · 칸 CSS 두 벌 · provider.test 분리 · generateDraft 래퍼
## 주의
- 커밋 전 `git diff --cached --stat` 확인(서브 `git rm` 이 스테이징한 삭제가 섞였던 일 있음) · 이름 0건 검사
