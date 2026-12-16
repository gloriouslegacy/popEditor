# 세션 메모 (갱신 2026-12-16 · 단계 7 완료 · v0.1.1 공개 · 세션 종료)
## 끝낸 것 (푸시됨)
- v0.1.0 공개 → 사용자 실사용 문제 → 릴리스·태그 삭제(사용자 결정)
- v0.1.1 공개 https://github.com/gloriouslegacy/popEditor/releases/tag/v0.1.1 (run 49764076312) · 자산 6개 · 피드 0.1.1(windows·linux) · 가이드 zip 43파일
- 사용자 실사용 확인(2026-12-16, v0.1.1): 시안 생성부터 출력까지 전부 동작 — 사용자 보고
- v0.1.1 내용: agy 1.5.31+ stream-json 실행·사용량 json(87e199d) · 상태줄 `기본 AI:` 배지(6670d5a) · 아이콘 P(9d76f53) · agy 모델 목록·기본 gemini-4-hydrogen-medium·목록 있으면 CLI 기본값 없음(fd4c9de·9ce73b5) · 가이드 캡처(11c2e69)
## 열린 것 (다음 세션)
- codex 모델 목록: app-server `model/list` 응답 꼴 실측 전 → CLI 기본값만(사용자 PC 실측 뒤)
- agy: 로그아웃 상태 stream-json·도구 권한 요청 동작 [모름] · 한도 문구를 stdout 전체에서 찾음(오분류 보고 오면)
- 가이드 가짜 ipc 버전 "0.1.1" 고정(scripts/guide/fake/backend.ts) — 다음 릴리스 전 Cargo.toml 에서 읽게 · guide:shots 출력 절대 경로
- fetched interned 해제·agy models 종료 때 취소(보안 낮음) · 표시 이름 양방향 문자 거르기(낮음)
- cdp.mjs send 시간 제한 없음 · updater requireSignedVersion(U7) · T1.6(실설치 업데이트) · store.rs 349/350줄
## 사용자 할 일
- 스크래치 폴더 임시 파일은 지워도 됨(/tmp/claude-1000/s/195640782678/scratchpad)
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt) · app/.vitest/ 커밋 금지 · 태그는 사용자 승인
