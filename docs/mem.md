# 세션 메모 (갱신 2026-12-15 · 커밋 ebed06a 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드·P15~P17 로그인 · F13 사용량 완료 · P14 모델 목록 조회 완료 · P18 PKCE·루프백(66ec0fa·6ad4ee1) · P19 OpenRouter 로그인(add8586·69c2b5b·59a3a84)
- 2026-12-15 레포 공개·보안 검사·이력 재작성(외부 앱 이름 제거)·문서 해시 교체 · 피드백 페이지 GitHub Pages(`docs/feedback/`, b0f1b77·4f048ab) · 화면 언어 한국어·English 결정(C15, 단계 5.5b)
- 2026-12-15 사용자 확정: **ChatGPT 앱 직접 로그인 연결 없앰**(F12 첫 줄, a31bbf0) — ChatGPT 요금제는 Codex CLI 로만, 연결 7종, 구독 claude→codex→agy. P20a·P20b(b8b1e50·72554f5)는 제거, P20~P22 취소. 제거 A(5a248a3)·문서(4dbf7a7)·B·T2(ebed06a) 끝. 설정 형식 v2 유지·옛 chatgpt 칸 읽을 때 버림(V-3). 분할안·결정 docs/nav-drafts/s55-chatgpt-removal.md
- 사용자 기준: ChatGPT 로그인·F13 세부는 참고 앱 로직을 따름(묻기 전에 참고 앱 코드부터 확인, 조사 메모는 docs/local/ 만)
## 진행 중
- P25 일반 항목 명령 `settings_set_general`·창 테마(implementer) · s55-structure.md 화면 발주 줄의 ChatGPT 항목 정리(documenter)
## 다음에
1. 화면 F1~F10(설정 AI 절 `refreshModels`·`modelsFailed` 회색 안내, prototype/*.html 의 ChatGPT 연결 요소 같이) → P30 → P31
2. 5.5b 명세 F 인터뷰(문구 키 누락 검사·날짜/숫자·폰트·AI 지시문 언어) · app/CLAUDE.md "화면 문구는 한국어" 줄은 5.5b 때
3. 남은 안내 파일: shell(상태줄 사용량)·prototype · login_session.rs 347/350 줄 — 다음에 만지기 전에 나눔
## 열린 것
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 `사용량` 실제 화면 · 게이트 DENY 감사 제안
- 단계 7·P30 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows 바인딩·브라우저 localhost 해석 · `[::1]` 묶기 실패 땐 v4 만(한계)
- 작은 것: 조회 모델 강도 공통 검사 · 앱 종료 때 모델 조회 최대 10초 · intern 4000 상한 · 캐시 TOCTOU · 테스트 대역 중복 · client.rs 348/350
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키 추가 땐 `domain.test.ts` · AiOverview 필수 칸 추가 땐 화면 테스트 11곳
