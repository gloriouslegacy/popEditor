# 세션 메모 (갱신 2026-12-15 · 커밋 36a9160 기준)
## 끝낸 것
- 단계 5.5 백엔드 P1~P25(P20~P22 취소 — ChatGPT 직접 연결 없앰, 연결 7종·구독 claude→codex→agy) · 화면 F1~F10 전부(설정 창 카드·로그인 흐름·연결 칩 생성/편집기·배지 3점·옛 ProviderField·ModelEffortField·ModelChip 삭제, 커밋 4f3cc03~074dd35)
- P30 자동 부분 1e67f69(연결 7종 종단·T12.8 키 노출 검사·오류 detail 은 JSON error.message 만·env 지우기 `cleared_envs` 단일 원천) · P31 문서 동기화 36a9160
- 메인 결정: 칩은 직접 고른 연결을 못 쓰게 돼도 유지(F5 예외 자동 전환 없음 우선) · 편집기 자동은 autoTarget id 로 보냄(jobs_edit 는 auto 불가) · 가짜 CLI env 기록은 지우기 목록만
- 2026-12-15 레포 공개·피드백 페이지 Pages · 화면 언어 한국어·English 결정(C15, 단계 5.5b)
## 다음에
1. P30 실제 확인(사용자 승인 2026-12-15: OpenRouter 무료 1회 + Anthropic 키 1회) — 사용자가 `npm run tauri dev` 로 진행 중. 끝나면 데이터 폴더(~/.local/share/io.github.gloriouslegacy.popeditor) 설정·로그에서 키 형식 문자열 개수만 검사, [추정] 응답 모양 실측 기록 → s55 표 P30 완료·로드맵 5.5 상태
2. 단계 5.5 끝 구조 점검(architect → docs/nav-drafts/s55-review.md) 결과로 정리 발주
3. 5.5b 명세 F 인터뷰(문구 키 누락 검사·날짜/숫자·폰트·AI 지시문 언어) · app/CLAUDE.md "화면 문구는 한국어" 줄은 5.5b 때
## 열린 것
- 남은 일: login_session.rs 347/350 나눈 뒤 CLI 로그인 실패 card 키 · 칩 모델 짧은 이름표(ConnRow.choice 칸) · `연결됨 · <종류>` 계정 종류 칸 · assets/pdf.rs 키 env 4개 복제 · AiOverview 옛 rows·badge·defaultProvider·testkit withConns 정리 · 모델 고르기 세 벌·Switch 두 벌
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 실제 화면 · 게이트 DENY 감사 제안
- 단계 7 실측: 모델 목록 응답 모양 · codex app-server·auth.json · agy 출력 칸 · 루프백 Windows·`[::1]` · WebKitGTK prefers-color-scheme·spellcheck 사전
- 작은 것: E_SAVE 문구에 경로 노출 · 설정 창 veil 클릭 닫기 없음 · 라이트 `--hover` 위 대비 미달 조합 금지 · client.rs 348/350 · 가짜 CLI /tmp 폴더 권한
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키 추가 땐 `domain.test.ts` · AiOverview 칸 추가 땐 makeOverview · 사용자 앱 실측 중엔 코드 수정 발주 금지(dev 재빌드)
