# 세션 메모 (갱신 2026-12-16 · 단계 7 진행 중)
## 끝낸 것 (푸시됨)
- 단계 7 결정 U1~U7·F16 추가(시뮬레이터·CLI 프롬프트) — docs/nav-drafts/s7-structure.md 맨 위 "결정" 절이 원천
- B1~B6(smoke.sh·ci.yml linux·release.yml·latest-json·release.md·노트 웹 주소·updater flush) · A1~A5·A7(캡처 ko·en 32장+targets.js, 1ab363f) · A6a check.mjs(0e411b5) · G1 guide.js·css(8a55f3d) · D1 ko(b375155)·D2 en(2f04b47) 본문, `guide:check` 두 언어 통과
- CI 1회차: clippy unused-mut(6e84281)·서명 암호(사용자 secret 재등록). 2회차(197a601): linux 통과, windows 는 projects 동시 삭제 시험 무한 대기로 60분 취소 → W1 수정 fdb44e8(rename 권한 거부 재시도·시험 바쁜 대기 제거·cargo test 15분 상한)
## 진행 중
- A6b: browser.mjs(guide:browser — 폭·시뮬레이터·복사·스크립트 끔, file·http) + release.yml zip 에서 CLAUDE.md 빼고 풀어서 check
## 다음
- A6b 검토·커밋 → 안내 파일 갱신 묶음(app/CLAUDE.md scripts/guide·guide:shots·guide:check·guide:browser·smoke.sh·latest-json·test:scripts, .github/CLAUDE.md release zip, docs/structure.md app/scripts 줄)
- ★가이드 사용자 확인(웹 https://gloriouslegacy.github.io/popEditor/guide/, 시뮬레이터 따라가기·프롬프트 1개 실제 AI) — 태그 전 필수(사용자 요청)
- ★CI 3회차 승인 받기(예산 2회 소진, W1 Windows 확인용) → B7 버전 0.1.0 → ★C5 태그(태그 보호 같이 묻기) → ★C6 공개 확인
## 사용자 할 일
- /tmp/guide-chrome-THFtpf 빈 폴더 1개 남음(지워도 됨)
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt 로 가이드 검사) · app/.vitest/ 커밋 금지 · 진행 로그 시각 date 실측 · store.rs 349/350줄(고치려면 분할 먼저) · 출력 인쇄 테스트는 실사용자 몫(사용자 확정)
