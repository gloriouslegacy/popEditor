# 세션 메모 (갱신 2026-12-15 · 커밋 3d8226d 기준 — 2026-12-15 이력 재작성 뒤 해시)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드·P15~P17 로그인 · F13 사용량 `완료`(ef9c5a7) · P14 모델 목록 조회 완료(909a397 → … → e85fe8d, 안내 파일 89d5842) · P18a PKCE(66ec0fa)
- 2026-12-15 레포 공개(사용자 전환) + 보안 검사(실제 비밀값 없음) + 외부 앱 이름 제거로 이력 재작성(사용자 force push, 옛 4be2ca7 → 66ec0fa), 문서 해시 교체(7c1e8b3). 로컬 도구 폴더 무시는 `.git/info/exclude`
- 사용자 확정 2026-12-15: 위조 콜백은 404 후 계속 대기(state 맞는 것만 인정, F12·V-6 수정 — 미커밋) · 화면 언어 한국어·English(C15, 3d8226d): OS 언어 기본·바로 적용·시안 문구는 입력 언어·로드맵 5.5b · 피드백 페이지(GitHub Pages `docs/feedback/`, 목업 강조, 두 언어)
## 진행 중
- P18b 루프백(미커밋 loopback.rs·tests·mod.rs·ai/auth CLAUDE.md·spec·connect): r2 검토 통과, r3 동시 처리 상한(보안 중간: 말없는 연결 폭주 굶김) 구현 중 → 검토 2건 → 커밋
- 피드백 페이지 옮기기·한영 전환 implementer 중 → 메인 검수 → `docs/.nojekyll` 과 커밋 → Pages 켜기는 사용자에게 물음(배포)
## 다음에
1. P19 OpenRouter(127.0.0.1 콜백 허용 [모름] 사전 확인, 토큰 저장·삭제 때 `usage.discard("openrouter")`, 정적 페이지 문구 카탈로그) → P20~P22 ChatGPT
2. 5.5b 명세 F 인터뷰(문구 키 누락 검사·날짜/숫자·폰트·AI 지시문 언어) → 화면 F1~F10(설정 AI 절 `refreshModels`·`modelsFailed` 회색 안내) → P25 → P30 → P31
3. 남은 안내 파일: shell(상태줄 사용량)·prototype·ai(links·cli_busy) · app/CLAUDE.md "화면 문구는 한국어" 줄은 5.5b 때
## 열린 것
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 `사용량` 실제 화면 · 게이트 DENY 감사 제안
- 단계 7·P30 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows 바인딩·브라우저 localhost 해석
- 작은 것: 조회 모델 강도 공통 검사 · 앱 종료 때 모델 조회 최대 10초 · intern 4000 상한 · `classify::app_error`·`Reply.status` 미사용(P21) · 캐시 TOCTOU · 테스트 대역 중복
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키 추가 땐 `domain.test.ts` · AiOverview 필수 칸 추가 땐 화면 테스트 11곳
