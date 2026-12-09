# app/src/shell — 앱 창 껍데기

역할: 명세 공통 "앱 창" — 왼쪽 사이드바(홈·프로젝트·프리셋·시안 생성·편집·출력, 아래 설정, 맨 위 메뉴 접기), 아래 상태줄(왼쪽 저장·업데이트 상태, 오른쪽 #connBadge·버전), 제목줄 아래 업데이트 알림줄(F1). 화면 전환 등록표. 제목줄은 OS 기본(직접 그리지 않음).
설계: docs/design/ui.md · docs/design/baseline.md D2 · docs/design/release.md R4·R8 · 명세 F1·F2

공개 진입점
- `AppFrame`(main.tsx 가 렌더) · `screens.ts`(화면 id → 라벨 키 `L_SCREEN_*`·컴포넌트·`needsProject` 등록표, `label` 은 format 으로 읽는 getter, 아이콘은 `<Icon name={id} />`)

동작 규칙
- 첫 렌더 뒤 `ipc.update.check()` 1회 + `loadAiOverview()` 1회(StrictMode 이중 실행은 같은 ref 로 막음) → 업데이트 없음: 표시 없음 / 있음: 알림줄 `새 버전 <x.y.z> — 지금 재시작 / 나중에` / 실패(E_IPC 포함): 상태줄 `업데이트를 확인하지 못했습니다`
- "지금 재시작" → `ipc.update.install()`. E_UPDATE_VERIFY·E_UPDATE_DOWNLOAD(그 밖 오류는 E_IPC)는 알림줄 문구를 그 메시지로 바꿔 표시. "나중에" → 이번 실행 동안 숨김
- 업데이트 확인이 끝나면 `ipc.smoke.ready({screen, update})` 1회(실패는 삼킴). 자동 설치·E_UPDATE_VERIFY·installing 표식은 백엔드 smoke 몫
- 메뉴 접기(T1.9): localStorage `pe_menu` = `open`·`min`. 목록 밖 값·읽기 실패는 펼침, 읽기·저장 실패는 WARN 한 줄만(화면은 바뀐 채)
- 상태줄 오른쪽은 settings 의 `ConnBadge`. 배지 클릭·사이드바 설정·`navigate("settings")` → `SettingsDialog` 모달(설정은 화면 전환이 아니라 모달, 등록표 항목은 사이드바 버튼용)
- 화면 상태는 shell 의 state(화면 id·열린 프로젝트 id, 라우터 없음). 모든 화면에 `ui/nav.ts` 의 ScreenProps 를 넘긴다. `navigate` 에 projectId 가 없으면 열린 프로젝트 유지. `needsProject` 화면(편집·출력)은 열린 프로젝트가 없으면 `NoProject`
- 창 끌어 놓기는 웹뷰가 받는다(tauri.conf `dragDropEnabled:false`). `useCancelWindowDrop` 이 window 의 dragover·drop 에서 파일 끌기(`dataTransfer.types` 에 Files)일 때만 기본 동작 취소(칸 밖에 놓은 파일로 웹뷰가 이동하는 것 방지, 텍스트 끌기는 그대로), 받는 칸은 각 화면이 처리
- 새 화면 = feature 폴더 + 등록표 1줄. 아직 없는 화면은 `ui` 의 Placeholder. 문구는 모두 카탈로그 키

의존
- 허용: `features/<x>`(index.ts 만), `ipc`(index 만), `ui`
- 금지: `@tauri-apps/*` 직접, feature 내부 파일, `prototype/`

테스트: `npm test -- shell` (Vitest, ipc 모의) — 업데이트 3상태·나중에·설치 실패·화면 전환·T1.10·메뉴 접기·StrictMode 1회·AI 배지·배지/사이드바 → 모달·창 끌어 놓기 취소(파일만)
