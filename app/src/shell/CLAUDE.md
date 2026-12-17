# app/src/shell — 앱 창 껍데기

역할: 명세 공통 "앱 창" — OS 제목줄 아래 가로 탭 줄 `TopNav`(왼쪽 홈·프로젝트·프리셋·시안 생성·편집·출력 아이콘+이름, 오른쪽 끝 설정, 접기 없음), 그 아래 업데이트 알림줄(F1), 화면, 맨 아래 상태줄(왼쪽 저장·업데이트 상태 + 화면 자리, 오른쪽 화면 자리 + 사용량 묶음·#connBadge·버전). 화면 전환 등록표. 저장된 테마·대화 글자 크기·화면 언어 적용. 제목줄은 OS 기본(직접 그리지 않음).
설계: docs/design/ui.md(메뉴 위치·색·`v0.3.0 화면 배치`) · docs/design/baseline.md D2 · docs/design/release.md R4·R8 · docs/design/connect.md V-10 · 명세 F1·F2·F9(출력 화면 등록)·F12·F14·F15(설정 창 스킬 절 열기) · v030.md F23·F26·F28 · s9-structure.md §1·§6

공개 진입점
- `AppFrame`(main.tsx 가 렌더) · `screens.ts`(화면 id → 라벨 키 `L_SCREEN_*`·컴포넌트·`needsProject`·`group` 등록표, `label` 은 format 으로 읽는 getter, 아이콘은 `<Icon name={id} />`)

동작 규칙
- 배치 순서: 탭 줄 → 업데이트 알림줄 → 화면 → 상태줄. AppFrame 이 내용 전체를 ui `StatusSlots` 로 감싸고, StatusBar 가 `useStatusTarget("left"|"right")` 로 자리 요소를 등록(빈 자리는 `display:none`) — 화면은 ui `<StatusSlot>` 으로 넣음(편집기 요소 수·확대, 프리셋 개수·저장 알림)
- T1.9 탭 줄: 등록표 순서대로 button, 지금 화면만 `aria-current="page"`·강조 배경(`--acc`), `group:"bottom"`(설정)은 오른쪽 끝. 키보드 Tab·Enter 로 이동. 메뉴 접기·`pe_menu` 저장값 없음
- 첫 렌더 뒤 `loadAiOverview()` 1회 → `useStartupUpdate`: `settings_get` 응답 뒤 `general.autoUpdate` 켬(불러오기 실패면 켬으로 봄)일 때만 `ipc.update.check()` 1회(StrictMode 이중 실행은 ref 로 막음). 없음: 표시 없음 / 있음: 알림줄 `새 버전 <x.y.z> — 지금 재시작 / 나중에` / 실패(E_IPC 포함): 상태줄 `업데이트를 확인하지 못했습니다` (T1.11)
- 설정 창 정보 절 `지금 확인` 의 새 버전(`onUpdateFound`) → 같은 알림줄 상태, "나중에" 로 숨겼어도 다시 그려 보임. 늦게 끝난 시작 확인은 그 값을 덮지 않음
- "지금 재시작" → `ipc.update.install()`. E_UPDATE_VERIFY·E_UPDATE_DOWNLOAD(그 밖 오류는 E_IPC)는 알림줄 문구를 그 메시지로 바꿔 표시(상태에 `AppError`, 그릴 때 formatError). "나중에" → 이번 실행 동안 숨김
- 시작 확인이 끝나면(끔이면 건너뛴 뒤 update=none) `ipc.smoke.ready({screen, update})` 1회(실패는 삼킴). settings_get 은 첫 상태 확인(행당 최대 약 11초)을 기다리므로 그만큼 늦음 — 스모크 90초 안. 자동 설치·installing 표식은 백엔드 smoke 몫
- 상태줄 오른쪽 묶음은 `FrameStatus`(settings `UsageStatus`·`ConnBadge`, 사용량 팝업 `표시 설정` → `openSettings("usage")`). 배지 클릭·탭 줄 설정·`navigate("settings")` → settings 의 `SettingsWindow` 큰 설정 창(화면 전환이 아니라 창, 시작 절 기본 AI). 창 열림·열 절·초점은 `useSettingsWindow()`(`{open, section, focus, openSettings(to?: "skills"|"usage"), close}`) — `"skills"` 면 스킬 절, `"usage"` 면 AI 절 + `focus="usage"`(사용량 묶음으로 스크롤·포커스, F26), 절 없이 열면 기본 절
- T12.11·T12.24 `useGeneralAttrs`(AppFrame 이 부름): settings 의 `useGeneral` 값으로 `<html>` 에 `data-theme`(dark·light)·`data-chat-font`(small·medium·large). 값 받기 전 system·medium. system 이면 `matchMedia('(prefers-color-scheme: dark)')` 구독, 언마운트·명시 테마면 해제
- F14 화면 언어(같은 훅): `general.language` → `pickLanguage(setting, navigator.language)`(ko·en 그대로, system 은 앞이 `ko` 면 ko·그 밖·빈 값 en — Rust `error::Lang::from_tag` 와 같은 규칙) → `<html lang>`·`ui` 의 `setLanguage`. 실행 중 OS 언어 변경은 따르지 않음. AppFrame 이 `useLanguage()` 를 구독해 트리 전체를 다시 그림. 화면이 상태에 담아 둔 폼·대화상자 오류 글은 다음 동작까지 옛 언어(Q4, 2026-12-15 사용자 확정)
- 화면 상태는 shell 의 state(화면 id·열린 프로젝트 id, 라우터 없음). 모든 화면에 `ui/nav.ts` 의 ScreenProps 를 넘긴다. `navigate` 에 projectId 가 없으면 열린 프로젝트 유지. `needsProject` 화면(편집·출력)은 열린 프로젝트가 없으면 `NoProject`
- 창 끌어 놓기는 웹뷰가 받는다(tauri.conf `dragDropEnabled:false`). `useCancelWindowDrop` 이 window 의 dragover·drop 에서 파일 끌기일 때만 기본 동작 취소, 받는 칸은 각 화면이 처리
- 새 화면 = feature 폴더 + 등록표 1줄. 문구는 모두 카탈로그 키, 색은 `ui/tokens.css` 변수만. 상태에 완성 문장 대신 코드·params·값을 담는다

의존
- 허용: `features/<x>`(index.ts 만), `ipc`(index 만, 테스트의 `ipc/overview.testkit` 직접 import 는 예외), `ui`
- 금지: `@tauri-apps/*` 직접, feature 내부 파일, `prototype/`

파일: AppFrame.tsx(+module.css·test, `useStartupUpdate` 포함, AppFrame 컴포넌트 76줄 — 80 상한, 더할 것은 떼어서) · FrameStatus.tsx · useSettingsWindow.ts · TopNav.tsx(+module.css·test) · StatusBar·UpdateBar(+css·test) · useGeneralAttrs.ts(+test) · language.test.tsx · usageLink.test.tsx(T26.3·T26.4) · screens.ts
테스트: `npm test -- shell` (Vitest, ipc 모의, matchMedia 기본 대역과 OS 언어 `ko-KR` 고정은 test/setup.ts) — 업데이트 3상태·나중에·설치 실패·화면 전환·T1.9·T1.10·T1.11·StrictMode 1회·AI 배지·배지/탭 줄 → 설정 창·`openSettings("skills")`·`openSettings("usage")`(T26.3)·창 끌어 놓기 취소·T12.11·T12.24·T14.2·T14.3 즉시 전환
