# 세션 메모 (갱신 2026-12-15 · 커밋 f473b93 기준)
## 끝낸 것
- 단계 5.5 백엔드 P1~P25 완료(P20~P22 취소 — ChatGPT 앱 직접 로그인 없앰, F12 첫 줄 a31bbf0, 연결 7종·구독 claude→codex→agy, 설정 v2 유지·옛 chatgpt 칸 읽을 때 버림). P25 일반 항목 명령·창 테마 5813690
- 화면: F1 ipc v2(2fac8bc·db019be·5212dd8·f17caa8, 테스트 고정값 `ipc/overview.testkit` makeOverview) · F2 탭 줄(6cd049d) · F3 테마·글자 크기(29e4634) · F7a connChoice(41800c9) · F4 큰 설정 창 AI·일반·정보(9796173) + F4c 시작 확인 autoUpdate·지금 확인 알림줄(f473b93)
- 2026-12-15 레포 공개·이력 재작성·피드백 페이지 Pages · 화면 언어 한국어·English 결정(C15, 단계 5.5b)
- 사용자 기준: ChatGPT 로그인·F13 세부는 참고 앱 로직(묻기 전 그 코드 확인, 조사 메모는 docs/local/ 만)
## 다음에
1. F5 구독 카드·로그인 흐름(F5a loginStore·aiStore order SubId → F5b SubCard·AiSection·`다시 확인` 제목줄) → F6 키·OpenRouter 카드(ProviderRow 삭제) → F7b 칩·팝오버(connChoice index 공개, 확인 중 표시) → F8 생성 → F9 편집기(ModelChip 삭제, 대화창 `--chat-font`) → F10 배지·providerError → P30 → P31
2. 5.5b 명세 F 인터뷰(문구 키 누락 검사·날짜/숫자·폰트·AI 지시문 언어) · app/CLAUDE.md "화면 문구는 한국어" 줄은 5.5b 때
3. 남은 안내 파일: prototype · login_session.rs 347/350 — 만지기 전에 나눔
## 열린 것
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 실제 화면 · 게이트 DENY 감사 제안
- 단계 7 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows·`[::1]` · WebKitGTK prefers-color-scheme 즉시 반영
- 작은 것: Switch·선택 묶음 두 벌(UsageSettings·GeneralSection) · E_SAVE 문구에 경로 노출(기존 카탈로그) · 설정 창 veil 클릭 닫기 없음 · 라이트 `--hover` 위 대비 미달 조합 금지 · client.rs 348/350
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키 추가 땐 `domain.test.ts` · AiOverview 칸 추가 땐 makeOverview
