# 세션 메모 (갱신 2026-12-10 · 단계 5 완료, 5.5 준비)
## 끝낸 것 (검토 통과·푸시, 최신 12bc4de)
- 단계 5 완료: F7(실제 claude 수정 중앙값 7.9초)·F8·F10 썸네일. P1~P32·P27 실측
- 단계 끝: 구조 점검 docs/nav-drafts/s5-review.md(§12 사용자 결정) · 설계 문서 4곳 갱신 · 정리 7건(jobs commands_edit 분리·lib.rs setup/commands·validate_design 분할·제공자/모델 부품 settings 로·providerError 하나로·편집기 훅 2개) · 안내 파일 15개·structure.md 동기화
- 규칙 추가: 주석 처리한 코드·안 쓰는 코드·불필요한 주석 금지(루트 CLAUDE.md, 2026-12-10)
## 결정 (2026-12-10 사용자 확정)
- 편집기: 왼쪽 전체 AI 대화·오른쪽 요소 목록+속성 · 모델 칩(이번 요청만, ID 표시) · 예시 요청 4개 · 확대·축소 제외
- 단계 5.5 = 참고 앱 AI '연결 방식' 전부(구독 카드·CLI 로그인 버튼·ChatGPT OAuth·API 키 직접·OpenRouter 무료), 예외 = 키링만·유료 동의 없음·우회 플래그 없음. 로컬 AI·엔드포인트·이미지·검색·스킬 안 함
- 5.5 설계: settings auth 모르는 값은 그 제공자만 기본값 · HTTP 는 ai 모듈 안 · 갱신 토큰만 키링, 접근 토큰 메모리
## 다음 (단계 5.5)
- 참고 앱 연결 동작 조사(스크래치 ext/참고 앱, 읽기만) → ChatGPT OAuth·Claude 약관 확인 → spec F2 재작성(물을 것: OpenRouter 목록 고정/조회, HTTP 오류 코드 E_NETWORK) → spec-reviewer → 5.5 ADR(architect: V-1~V-4) → 구조안·발주
- 사소(5.5 중 같이): ReapplyDialog null → run 안 실패 · Modal z-index · 확인 중 경과 초 멈춤 · 안전 여백 배지 겹침 · E_FILE_SIZE 문구 내부 경로 · design.json 4MiB 경계 테스트 · edit_tests 494줄 · KNOWN_KEY_ENVS 이름 · 칸 CSS 두 벌 · provider.test 분리 · generateDraft 래퍼
## 열린 것
- [모름] Tauri 웹뷰 끌어 놓기·popasset · libfuse2 · KWallet · hayro 품질 · codex·agy 수정 응답 형식 · OAuth 토큰 길이 · CLI 로그인이 TTY 없이 브라우저 띄우는지
- 사용자: Mac 원격, 리눅스 GUI 못 봄 → 화면 확인은 그림(SendUserFile)
