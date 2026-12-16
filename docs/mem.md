# 세션 메모 (갱신 2026-12-16 · 단계 7 진행 · v0.1.1 준비)
## 끝낸 것 (푸시됨)
- v0.1.0 공개 → 사용자 실사용에서 문제 → 릴리스·태그 삭제(사용자 결정, 피드 404) · 로드맵 단계 7 "진행"(aca1bb6)
- 87e199d agy 1.5.31+ 대응(stdin stream-json 한 줄·마지막 result 줄 SUCCESS 만·오류 설명에 모델 글 제외·usage `--output-format json`) · 47654f4 ai-cli.md
- 6670d5a 상태줄 배지 `기본 AI:` + 연결된 것만·`AI 연결 안 됨`(F12 T12.27) · 9d76f53 아이콘 c(흰 P+노란 원, icons/source.svg)
- fd4c9de·9ce73b5 agy 모델 목록 `agy models`(id 거르기 1~64·`-` 시작 거부, 표시 이름, 목록 있으면 CLI 기본값 뺌, 기본 gemini-4-hydrogen-medium) + 화면 열 때 새로 고침(HTTP·agy·direct, 60초) · 명세 F2 65행(c0bf9d3·700672c)
- 70d9b0b 버전 0.1.1 · docs/release-notes/v0.1.1.md
## 진행 중
- 가이드 캡처 다시 찍기(guide:shots·check·browser) — 본문 옛 배지 글 있으면 문서 발주
- 그다음: 사용자에게 v0.1.1 태그 승인 묻기 → release.yml → 자산·피드 확인
## 열린 것
- codex 모델 목록: app-server `model/list` 응답 꼴 실측 전 → CLI 기본값만(사용자 PC 실측 뒤)
- agy: 로그아웃 상태 stream-json 동작·도구 권한 요청 동작 [모름] · 한도 문구를 stdout 전체에서 찾음(오분류 보고 오면)
- fetched interned 해제·agy models 종료 때 취소(보안 낮음) · 표시 이름 양방향 문자 거르기(낮음)
- cdp.mjs send 시간 제한 없음 · updater requireSignedVersion(U7) · T1.6 · store.rs 349/350줄
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt) · app/.vitest/ 커밋 금지 · 태그는 사용자 승인
