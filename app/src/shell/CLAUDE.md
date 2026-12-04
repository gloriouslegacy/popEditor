# app/src/shell — 앱 창 껍데기

역할: 명세 공통 "앱 창" — 왼쪽 사이드바(홈·프로젝트·프리셋·시안 생성·편집·출력, 아래 설정), 아래 상태줄(왼쪽 저장·업데이트 상태, 오른쪽 #connBadge·버전), 제목줄 아래 업데이트 알림줄(F1). 화면 전환 등록표. 제목줄은 Windows 기본(직접 그리지 않음).
설계: docs/design/baseline.md D2 · docs/design/release.md R4·R8 · 명세 F1

공개 진입점
- `AppFrame`(main.tsx 가 렌더) · `screens.ts`(화면 id → 라벨·아이콘·컴포넌트 등록표)

동작 규칙
- 첫 렌더 뒤 `ipc.update.check()` 1회 → 없음: 표시 없음 / 있음: 알림줄 `새 버전 <x.y.z> — 지금 재시작 / 나중에` / 실패: 상태줄 `업데이트를 확인하지 못했습니다`
- "지금 재시작" → `ipc.update.install()`. E_UPDATE_VERIFY·E_UPDATE_DOWNLOAD 는 알림줄 문구를 그 메시지로 바꿔 표시. "나중에" → 이번 실행 동안 숨김
- 업데이트 확인이 끝나면 `ipc.smoke.ready({screen, update})` 호출(스모크 모드 아니면 백엔드가 무시)
- 화면 상태는 shell 의 state 하나(라우터 없음). 새 화면 = feature 폴더 + 등록표 1줄
- 아직 없는 화면은 `ui` 의 Placeholder 로 자리만

의존
- 허용: `features/<x>`(index.ts 만), `ipc`, `ui`
- 금지: `@tauri-apps/*` 직접, feature 내부 파일, `prototype/`

테스트: `npm test -- shell` (Vitest, ipc 모의) — 업데이트 3상태·나중에·화면 전환
