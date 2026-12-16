# 세션 메모 (갱신 2026-12-16 · 단계 7 완료 · v0.1.1 공개 · F17 공개 웹 첫 화면 완료)
## 끝낸 것 (푸시됨)
- v0.1.1 공개 https://github.com/gloriouslegacy/popEditor/releases/tag/v0.1.1 · 사용자 실사용 확인(생성~출력)
- F17(docs/spec/site.md): Pages 루트 첫 화면 ko·en(https://gloriouslegacy.github.io/popEditor/) + 가이드 새 디자인 — 사용자 참고 화면 2장 꼴(흰·회색 밴드, 4색, 노선 흐름, 노랑 프롬프트 상자) · 3309346 · Pages 배포 성공·200
  - 공통 `docs/guide/theme.css`(295/300줄 — 더 늘면 parts.css 로 나눔) · Pretendard 부분집합 3벌 800KB 자체 호스팅(OFL)
  - 검사 확장: guide:browser 서버 루트 `docs/`, 첫 화면 판정 `app/scripts/guide/site.mjs`, 432건 통과
- Pages "errored" 는 연달아 푸시해 취소된 빌드였음(배포 실행은 성공) — `.nojekyll` 은 원래 있음
## 열린 것 (다음 세션)
- codex 모델 목록: app-server `model/list` 응답 꼴 실측 전 → CLI 기본값만(사용자 PC 실측 뒤)
- agy: 로그아웃 상태 stream-json·도구 권한 요청 동작 [모름] · 한도 문구를 stdout 전체에서 찾음
- 가이드 가짜 ipc 버전 "0.1.1" 고정(scripts/guide/fake/backend.ts) — 다음 릴리스 전 Cargo.toml 에서 읽게
- F17 낮음: browser.mjs 서버 심볼릭 링크 검사 없음 · 탭·복사·목차 검사는 스크래치에만(guide:browser 로 안 옮김) · Firefox file:// 에서 en 가이드 글꼴 폴백[추정] · 실기기(Windows·Android·Mac) 확인 안 함
- fetched interned 해제·agy models 종료 때 취소 · 표시 이름 양방향 문자 거르기 · cdp.mjs send 시간 제한 · updater requireSignedVersion(U7) · T1.6 · store.rs 349/350줄
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt) · 참고한 웹 페이지 이름·주소도 레포에 안 남김 · app/.vitest/ 커밋 금지 · 태그는 사용자 승인
