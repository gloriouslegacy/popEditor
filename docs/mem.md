# 세션 메모 (갱신 2026-12-16 · 단계 7 진행 중 · 커밋 8afd006)
## 끝낸 것 (푸시됨)
- 단계 7 결정 U1~U7·F16 추가(시뮬레이터·CLI 프롬프트) — docs/nav-drafts/s7-structure.md 맨 위 "결정" 절이 원천(M4 추가: T16.7 브라우저 판정은 로컬 guide:browser 로 갈음)
- B1~B6 · A1~A5·A7(캡처 ko·en 32장+targets.js) · A6a check.mjs · A6b browser.mjs(4ae2f96, r2 경로 가림·판정 영역 24px·서버 400) · G1 guide.js·css · D1 ko·D2 en 본문
- 안내 파일 묶음(ea50380): app/CLAUDE.md scripts 줄 · .github/CLAUDE.md release job·zip 검사 · docs/guide/CLAUDE.md 검사 줄 · structure.md app/scripts·docs/guide
- CI 2회 소진: 1회차 clippy·서명 암호 / 2회차 linux 통과·windows 시험 무한 대기 → W1 수정 fdb44e8(Windows 미확인)
- 가이드 ② claude 프롬프트 1개 실제 claude CLI(도구 없음)로 실행 → 답 3.5KB(스크래치 guide_prompt/answer.md, 참고용)
## 다음 (모두 ★ 사용자)
- ★가이드 사용자 확인(웹 https://gloriouslegacy.github.io/popEditor/guide/, 시뮬레이터·프롬프트 1개 실제 AI) — 사용자가 직접 봄(2026-12-16)
- CI 3회차 Windows 시험 4건 실패(무한 대기는 해소) → f99b6a2(app/.gitattributes LF·시험 2파일) → CI 4회차 49739751381 Windows·Linux 통과 → B7 버전 0.1.0(241a81f) · 로컬 guide:browser 356건 통과
- ★C5 v0.1.0 태그: 사용자 가이드 확인 뒤 사용자가 '태그' 라고 하면(태그 보호 없음, 2026-12-16 사용자 확정) → release.yml 감시 → ★C6 공개 확인
## 열린 것
- cdp.mjs `send` 시간 제한 없음(Chrome 무응답 때 검사 멈춤, 별도 발주) · guide:browser 외부 요청은 기록만(차단 안 함)
## 사용자 할 일
- /tmp/guide-chrome-THFtpf 빈 폴더 1개 남음(지워도 됨)
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt 로 가이드 검사) · app/.vitest/ 커밋 금지 · 진행 로그 시각 date 실측 · store.rs 349/350줄(고치려면 분할 먼저) · 출력 인쇄 테스트는 실사용자 몫(사용자 확정)
