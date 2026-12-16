# 세션 메모 (갱신 2026-12-17 · v0.1.2 공개)
## 끝낸 것 (푸시됨)
- F2 모델·강도 갱신(2026-12-17, spec F2 66행): codex 목록을 `codex debug models` 에서 읽음(예비 목록 Luna·Astra·6.3 Astra, 기본 Luna·보통, Sol 고정 목록에서 뺌)·강도 low~max 공통 + 실행 때 낮춤·`exec` 뒤 `-m`·`-c model_reasoning_effort` · claude Fable · openai 6.3 Astra · agy `gemini-` 시작·orchestrator 없음(캐시도)
- 표시 이름 양방향·영폭·서식 문자 거부 · 가이드 가짜 백엔드 버전 Cargo.toml 에서 읽음
- v0.1.2 공개 https://github.com/gloriouslegacy/popEditor/releases/tag/v0.1.2 (release.yml verify·windows·linux·publish 성공)
- 실제 codex 0.178.0 무료 계정 `-m gpt-6-luna -c model_reasoning_effort=max` 성공(답 ok)
## 열린 것
- 사용자 실사용 확인: Codex 모델 목록·강도·AGY 목록
- Mac: 다음 릴리스 때 검토(2026-12-17 사용자 결정) — 조사 docs/nav-drafts/mac-survey.md
- codex exec 가 "approval" WARNING 을 stderr 에 냄 — 분류에 영향 있는지 [모름]
- agy: 로그아웃 상태 stream-json·도구 권한 요청 동작 [모름] · 한도 문구를 stdout 전체에서 찾음
- 낮음: fetched interned 해제 없음(상한까지만)·종료 때 목록 조회 자식 안 끊음(10초 마감)·cdp.mjs send 시간 제한·updater requireSignedVersion(U7)·T1.6·store.rs 349/350줄
- F17 낮음: browser.mjs 심볼릭 링크 검사·Firefox file:// en 글꼴 폴백[추정]·실기기 확인 안 함
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt) · app/.vitest/ 커밋 금지 · 태그는 사용자 승인
