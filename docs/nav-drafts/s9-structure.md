# 단계 9 구조안 — v0.3.0 F23~F29 (초안, architect 2026-12-17)

근거: 명세 `docs/spec/v030.md` F23~F29 · `docs/nav-drafts/s8-structure.md`(꼴·§11) · `docs/structure.md` · `docs/design/ui.md` 160~167행 · 안내 파일(app·ui·features·shell·editor·projects·presets·settings·home·.github) · 목업 `prototype/v2-{editor-a,home,projects,presets,settings-general}.html` · 코드 확인(아래 [실측] 마다 파일).
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 결정마다 **포기하는 것**을 적는다. 되돌리기 어려운 것은 **(되돌리기 어려움)**.

## 0. 결론 (메인이 읽을 칸)
- **새 모듈 없음(화면).** 새 공용 부품 하나 `ui/statusSlot.tsx`(상태줄 자리 계약 — shell 이 자리를 갖고 화면은 내용만 끼움). 백엔드는 새 파일 `src-tauri/src/notices.rs`(명령 `app_notices` 하나), 스크립트는 새 폴더 `app/scripts/notices/`.
- **`ScreenProps` 는 바꾸지 않는다** [실측]: 홈 띠의 `설정 열기` 는 F22 단추와 같은 `navigate("settings")`(= AI 절, GenerateScreen.tsx:29) 로 충분하고, `표시 설정` 링크는 shell 이 그리는 `UsageStatus` 안이라 shell 콜백 prop 으로 닿는다. 넓어지는 것은 shell 안 `useSettingsWindow`·`SettingsWindow` 의 `focus` 하나.
- **F24 저장 경계 검사는 지금 없다** [실측]: `projects_save_design(design: Design)` 이 타입 인자라 `align: "justify"` 는 Tauri 인자 역직렬화에서 실패 → 화면에는 `E_IPC`(ipc/invoke.ts:43). → 인자를 `Box<RawValue>` 로 받아 `E_FORMAT(design)` 으로(jobs/commands_edit.rs `parse` 와 같은 꼴). JS 쪽 계약(JSON 모양)은 그대로.
- **F27 실측**: npm 운영 의존 5개(lock v3 `dev` 없는 항목, lock 에 `license` 칸 없음 → 설치된 package.json 에서), Rust 바이너리 크레이트 Windows 351·Linux 440·합집합 465(proc-macro·빌드·dev·레포 크레이트 제외), 라이선스 파일 없는 것 Rust 7 + npm 1(`@tauri-apps/plugin-log` 는 `LICENSE.spdx` 뿐), 같은 원문 묶은 뒤 원문 292종·약 0.94MB.
- 가장 비싼 문제: ① 라이선스 원문 없는 8개 — 생성 스크립트가 실패해야 하므로 손으로 정한 대체표(`overrides.json`)가 필요하고 그중 `dlopen2`(MIT) 는 레포 밖 원문이 필요 [모름 — 위치 미확인] ② 상태줄에 화면별 내용을 넣는 길이 지금 없음(SaveStatus 만 모듈 저장소로 특례) ③ 350/300줄 근접 파일 5개(§7).
- 발주 **34건**(documenter 2·runner 1·implementer 31). 순서·병렬은 §9.

## 1. 상태줄 자리 계약 (F23 `요소 n개`·확대, F28 프리셋 알림)

### 1-1. 지금 [실측]
- shell `AppFrame` 이 `StatusBar` 에 `left`(editor `SaveStatus` + 업데이트 실패)·`usage`(settings `UsageStatus`)·`connBadge`·`version` 을 넘긴다. 화면이 상태줄에 무엇을 넣는 길은 없다. `SaveStatus` 는 editor 모듈 저장소(useAutosave 의 `useSyncExternalStore`)를 shell 이 늘 그리는 특례.
- 목업 순서: 왼쪽 `자동 저장됨 …`·`요소 7개` / 오른쪽 사용량 → 배지 → 버전 → `#zoom`(맨 끝).
- AppFrame 컴포넌트 78줄(80 상한) [실측 shell CLAUDE.md].

### 1-2. 권장안 A — 포털 자리 `ui/statusSlot.tsx` [제안]
| 이름 | 꼴 | 무엇이 바뀔 때 수정되는가 |
|---|---|---|
| `StatusSlots` | provider 컴포넌트. state `{left: HTMLElement|null, right: HTMLElement|null}` | 자리 수(왼쪽·오른쪽 밖의 자리)가 바뀔 때 |
| `useStatusTarget(side)` | shell `StatusBar` 가 자리 span 에 거는 ref 콜백 | 〃 |
| `<StatusSlot side="left"|"right">` | 화면이 그 안에 내용을 넣음 → `createPortal`. host 없으면 아무것도 안 그림 | 〃 |
- 배치: `StatusBar` 의 `.left` 안 맨 끝(SaveStatus·업데이트 실패 뒤, `role=status aria-live=polite` 안 — 저장 알림이 읽힘)에 왼쪽 자리, 버전 뒤에 오른쪽 자리(`flex: none`).
- 화면은 자기 트리 안에서 `<StatusSlot>` 을 그리므로 상태가 화면 컴포넌트에 남고, **화면을 떠나면(언마운트) 저절로 비워짐** — F28 "떠나면 알림 비움"·F23 "다시 들어오면 맞춤" 이 별도 코드 없이 맞음.
- 1024px(T21.6): 오른쪽 자리·배지·버전은 `flex:none`, 사용량 묶음은 지금처럼 `+n` 까지 먼저 접히고(useFold, min-width), 그다음 `.left` 가 말줄임. en 합계 추정 ≈ 왼쪽 190 + 사용량 최소 120 + 배지 170 + 버전 50 + 확대 260 + 간격 80 = 870px < 1000 [추정]. 실측은 마감 runner(§9 Z9) 의 1024×700 en 캡처.
- 의존: ui 가 `react-dom`(createPortal)을 쓰게 됨 → ui 안내 "허용: react" 에 `react-dom` 추가.
- 포기하는 것: 상태줄 내용의 DOM 위치와 React 트리 위치가 다름(포털) — 이벤트는 화면 트리로 버블(shell 이 잡지 않음, 받아들임). feature 시험은 host 를 감싸야 보임(시험 도우미 1개).

### 1-3. 대안
- **B — 모듈 저장소(SaveStatus 꼴)**: editor·presets 가 `ZoomStatus`·`PresetStatus` 를 index 로 내보내고 shell 이 `screen === "editor"` 일 때 그림. 얻는 것: 새 ui 부품 없음, 기존 특례와 같은 꼴. 포기: shell 이 화면별 분기를 알게 됨(화면 추가 = shell 수정), 확대 값이 모듈 전역이라 "다시 들어오면 맞춤"·"떠나면 비움" 을 손으로 지워야 함, 화면 2곳 × 상태 2벌.
- **C — `ScreenProps.setStatus(node)`**: 화면이 effect 로 ReactNode 를 올림. 포기: 렌더마다 shell state 갱신·낡은 클로저. → 권장 A.
- `SaveStatus` 는 지금처럼 shell 이 늘 그린다(불변) — 프리셋 화면 왼쪽에 편집기의 `자동 저장됨` 이 남아 보일 수 있다 [실측 useAutosave: 떠날 때 idle 로 돌리지 않음]. 메인 결정 후보 M1(§10).

## 2. F23 확대·축소·요소 수

### 2-1. 지금 [실측]
- `EditorScreen.tsx` 의 `useFitScale`(ResizeObserver, `min((W−48)/w, (H−48)/h)`) → `Workspace` → `Stage scale`. `Stage` 는 `w*scale` 크기로 그리고, `useStagePointer`·`dragTo` 는 이미 배율로 나눠 정수(F8) → **Stage·useStagePointer·geometry 는 바꿀 것 없음**.
- 가운데 칸 `.stage`(Editor.module.css 219행) = `display:grid; place-items:center; overflow:hidden` — 캔버스가 칸보다 크면 잘리고 스크롤 없음. `place-items:center` 는 넘칠 때 앞쪽을 못 닿게 자름.

### 2-2. 파일
| 파일 | 역할 | 수정되는 때 |
|---|---|---|
| 새 `editor/zoomRules.ts`(+test, 순수) | `shown(scale)` = 반올림 정수 % · `step(scale, ±10)` = shown±10 을 10~200 으로 붙임 · `slider(scale)` = 범위로 붙인 값 · `fromSlider(n)` | 배율 규칙(범위·간격) |
| 새 `editor/useZoom.ts` | `useFitScale` 을 옮겨 옴 + 모드(`fit`·손 배율 n%) · 맞춤이면 칸 크기 변화 때 다시 잼, 손 배율이면 유지 · 배율 바뀔 때 보이는 가운데 비율을 기억했다가 layout effect 에서 scrollLeft·Top 복원 | 확대 상태·스크롤 유지 |
| 새 `editor/ZoomBar.tsx` + `Zoom.module.css` | `role=group aria-label=L_ZOOM` · `−`(L_ZOOM_OUT, minus 아이콘) · `<input type=range min=10 max=200 step=1 aria-valuetext="n%">` · `+`(L_ZOOM_IN) · `<output>n%</output>` · `맞춤`(L_ZOOM_FIT) | 확대 단추 모양 |
| `editor/EditorScreen.tsx`(267) | `Workspace` 가 `useZoom` 을 쓰고 `<StatusSlot right><ZoomBar/></StatusSlot>`·`<StatusSlot left>{L_EDITOR_ELEMENTS}</StatusSlot>` | 배치 |
| `editor/Editor.module.css`(281) | `.stage` → `overflow:auto`, 가운데 정렬은 자식 `margin:auto`(넘치면 0 으로 붙어 앞쪽부터 스크롤) [추정 — 두 웹뷰 확인은 Z9] | 가운데 칸 스크롤 |
- 확대 상태는 `Workspace` 컴포넌트 메모리 → 편집기를 떠나면 사라지고 다시 들어오면 맞춤(T23.4). 되돌리기·저장과 무관(불변).
- 포기하는 것: 200% × 16384px 시안이면 DOM 이 32768px 폭 — 웹뷰 그리기 비용 [모름, 실측 안 함]. 휠·핀치 확대는 없음(명세 입력에 없음).

## 3. F26 설정 창 여는 계약·홈 띠

### 3-1. 계약 [제안]
- `ui/nav.ts` `ScreenProps.openSettings(section: "skills")` **그대로**.
- shell `useSettingsWindow.openSettings(to?: "skills" | "usage")` — `"usage"` = 절 `ai` + `focus: "usage"`. `SettingsWindow` props 에 `focus?: "usage"` 추가.
- 포커스 자리: `Window` 의 열림 effect 안에서 `win.focus()` 뒤 `[data-focus="usage"]`(UsageSettings 의 `h3`, `tabIndex=-1`)를 찾아 `scrollIntoView({block:"start"})`·`focus()`. 이유: React effect 는 자식 먼저 → 자식이 잡은 포커스를 `Window` 가 `win.focus()` 로 빼앗음 [실측 SettingsWindow.tsx 36행]. jsdom 에 `scrollIntoView` 가 없어 시험 setup 에 대역 또는 `?.()` [추정].
- 링크 흐름: `UsagePopup` 바닥에 `표시 설정`(L_AI_USAGE_SETTINGS) → `UsageBar` 의 `close()`(포커스를 연 칩으로 돌림 — 그래야 설정 창 닫힐 때 복귀 대상이 살아 있음) → `onOpenSettings()` → shell `openSettings("usage")`. `UsageStatus`·`UsageBar`·`UsagePopup` 에 `onOpenSettings` prop 한 줄씩.
- 포기하는 것: 설정 창이 절 안 묶음 하나(usage)만 아는 특례. 두 번째 포커스 대상이 생기면 `focus` 를 문자열 합집합으로 넓힘(도입 조건).

### 3-2. 홈 띠
- 데이터 출처: settings index 의 `useAiOverview`(이미 공개) + 새 순수 함수 `aiLead(ov)` → `"checking" | "default" | "noDefault" | "noAi"`(지금 `ConnBadge` 의 `Lead` 분기를 뗌, 새 `settings/aiLead.ts`). 띠 = `aiLead === "noDefault"`(배지 `기본 AI 없음` 과 한 원천 — T26.1). 고르면 aiStore 구독으로 바로 사라짐.
- 문구는 기존 키 재사용 [실측]: `I_AI_PICK_DEFAULT`(설정에서 기본 AI 를 고르세요)·`L_GEN_OPEN_SETTINGS`(설정 열기). 단추 → `navigate("settings")`. 아이콘 `info`(있음). `role="status"`(목업).
- 새 간선 home → settings(index). features 규칙상 허용(settings 는 다른 feature 를 import 하지 않음 — 순환 없음).
- 대안: settings 가 `DefaultAiNotice` 컴포넌트를 내보냄 — 포기: 홈 화면 배치(맨 위·여백)가 settings CSS 로 감. → 권장 순수 함수.

## 4. F27 오픈 소스 고지

### 4-1. 판정 규칙 [제안, 실측 숫자]
| 항목 | 규칙 |
|---|---|
| npm 운영 의존 | `app/package-lock.json`(lockfileVersion 3) `packages` 에서 루트("") 빼고 `dev`·`devOptional` 이 없는 항목 = 5개 [실측: @tauri-apps/api·plugin-log·react·react-dom·scheduler]. 버전은 lock, 라이선스 식은 `node_modules/<이름>/package.json` 의 `license`(lock 에 칸 없음 [실측]) — 없으면 실패 |
| Rust 크레이트 | `cargo metadata --format-version 1 --locked --filter-platform <t>` 를 `x86_64-pc-windows-msvc`·`x86_64-unknown-linux-gnu` 두 번(셸 없이 execFile). `resolve.root` 에서 `dep_kinds` 에 `kind == null`(normal) 이 있는 간선만 따라감 → 빌드·dev 제외. proc-macro 크레이트는 넣지 않고 그 아래로도 안 감(바이너리에 안 들어감). `workspace_members` 제외. 두 결과 합집합 = 465 [실측] |
| 라이선스 파일 | 패키지 루트(하위 폴더 안 봄)에서 이름이 대소문자 무시 `LICENSE*`·`LICENCE*`·`COPYING*`·`NOTICE*`·`UNLICENSE*` 이고 확장자 `.spdx` 가 아닌 것 전부 + Cargo `license_file` 칸. 둘 이상이면 모두(MIT·Apache 둘 다 — 고르는 규칙 없음) |
| 못 찾음 | `overrides.json` 에 없으면 **스크립트 실패**(패키지 목록 출력, 빈 칸으로 안 넘어감). 쓰이지 않는 override 도 실패(낡은 표 방지) |
| 같은 원문 묶기 | 줄바꿈 CRLF→LF·줄 끝 공백 제거 뒤 바이트가 같으면 한 번. 원문마다 `Used by: a 1.0, b 2.3` |
| 출력 | `app/src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt` UTF-8·LF, 이름·버전 순 정렬, 시각·절대 경로 없음(레지스트리 경로에 홈 폴더가 들어감 — 출력 금지) |
| 로고·폰트 | 새 원천 `app/scripts/notices/app-assets.en.txt`(로고 2종 출처·라이선스, lobehub MIT 원문 — `docs/third-party-notices.md` 의 앱 부분 영어판). 폰트 OFL 원문은 `resources/fonts/OFL-*.txt` 를 그대로 읽어 붙임(복제 없음). 웹 글꼴(docs/guide)은 앱에 안 묶여 넣지 않음 |

대체가 필요한 8개 [실측] — `overrides.json` 초안:
| 패키지 | 라이선스 식 | 대체 원문 |
|---|---|---|
| cargo `alloc-stdlib` 0.2.4·0.3.0 | BSD-3-Clause | `cargo:alloc-no-stdlib` 의 LICENSE(같은 저자·저장소 [추정]) |
| cargo `selectors` 0.41.0 | MPL-2.0 | `cargo:cssparser` 의 LICENSE(MPL-2.0 표준 원문) |
| cargo `krilla`·`krilla-svg`·`libappindicator-sys` | MIT OR Apache-2.0 류 | Apache-2.0 표준 원문(집합 안 어느 크레이트의 `LICENSE-APACHE` 하나를 지정) |
| cargo `dlopen2` 0.8.2 | MIT | **저작권 줄이 든 원문이 레포 밖** [모름] → `app/scripts/notices/texts/dlopen2-LICENSE.txt` (결정 필요 Q2) |
| npm `@tauri-apps/plugin-log` 2.10.2 | MIT OR Apache-2.0 | `cargo:tauri-plugin-log` 의 라이선스 파일(같은 프로젝트) |

### 4-2. 고지 파일 자리·읽기 — 권장 `include_bytes!` [제안]
- 레포 선례: 내장 폰트·스킬·모델 카탈로그·문구 카탈로그가 모두 `include_bytes!`/`include_str!` [실측 fonts/builtin.rs·skills/builtin.rs·error.rs]. `tauri.conf.json` 에 `bundle.resources` 가 없다 [실측].
- 새 `src-tauri/src/notices.rs`(+인라인 시험): `include_bytes!("../resources/notices/THIRD-PARTY-NOTICES.txt")` → `check(bytes, max) -> Result<String, AppError>`: `len > noticesMaxBytes` → `E_FILE_SIZE{file:"THIRD-PARTY-NOTICES.txt", limit:"4"}` / 빈 값·UTF-8 아님 → `E_FILE_BROKEN{file}`(둘 다 기존 코드). 명령 `app_notices() -> String`(handlers 등록), 화면 `ipc.app.notices()`(ipc/index.ts 의 `app` 에 한 줄).
- limits 새 키 `noticesMaxBytes: 4194304`(4 MiB — 실측 원문 0.94MB + 목록 약 30KB [추정] 의 4배 여유). 시험에서 묶인 파일 ≤ 상한 단정.
- 화면: 새 `settings/NoticesDialog.tsx` — `Modal wide`, 제목 `L_ABOUT_NOTICES`, 본문 `<pre tabIndex=0>`(키보드 스크롤·선택 복사). `AboutSection` 의 `L_ABOUT_SOURCE` 묶음 첫 줄 `오픈 소스 고지` + `고지 보기`: 누르면 `app.notices()` → 성공이면 창, 실패면 그 줄 아래 오류(`formatError`)·창 안 엶. Esc·포커스 복귀는 Modal·focusTrap(안쪽 창만) 그대로.
- 명세와 다른 점: "고지 파일 없음" 은 실행 중이 아니라 **빌드 실패**가 된다(더 이른 실패). 실행 중 "못 읽음" = 빈 값·UTF-8 아님. F27 예시 한 줄 바꿈 → 메인 결정 M3.
- 포기하는 것: 실행 파일이 약 1MB 커짐 [추정]. 고지만 바꾸려 해도 다시 빌드(의존이 바뀌면 어차피 빌드).
- 대안 B — Tauri `bundle.resources` + `resource_dir()` 읽기: 얻는 것 명세 문구("파일 없음" 실행 중 오류) 그대로. 포기 tauri.conf 변경·개발/AppImage/NSIS 경로 차이·실제 I/O 실패 모드·스모크 확인 필요. 대안 C — 화면이 `import("./notices.txt?raw")` 지연 청크: 명령 0개. 포기 앱 데이터 원천이 화면 쪽에 생기고 크기 검사가 TS 에만, 명세 "읽기 명령(Rust)" 과 다름. → 권장 A.

### 4-3. 스크립트·검사
| 파일 | 역할 | 수정되는 때 |
|---|---|---|
| 새 `scripts/notices/rules.mjs` | 순수: npm 고르기·cargo 그래프 걷기·라이선스 파일 고르기·override 적용·묶기·글 만들기·지문 계산 | 판정 규칙 |
| 새 `scripts/notices/generate.mjs` | CLI(`npm run notices`): cargo metadata 두 번·node_modules 읽기 → rules → 파일 쓰기(임시 파일 → rename) | 실행 방식 |
| 새 `scripts/notices/check.mjs` | lock 지문만 비교(cargo·node_modules 없이 동작) | 검사 |
| 새 `scripts/notices/overrides.json` · `app-assets.en.txt` · (Q2 면) `texts/` | 대체표·앱 자산 영어 고지 | 손으로 정한 원천 |
| 새 `scripts/notices/notices.test.mjs` | node --test, 가짜 lock·node_modules·metadata 를 시험 안에서 임시 폴더에 만듦(고정 파일 없음) | 규칙 시험 |
- **lock 과 어긋남(T27.3)**: 고지 머리 줄 `lock-fingerprint npm=<sha256 앞 16> cargo=<…>`. npm = 운영 항목 `이름@버전` 정렬 목록의 해시, cargo = `Cargo.lock` 의 `source` 있는 `[[package]]`(레포 크레이트 제외 — 버전 올림마다 다시 만들지 않게) `이름@버전` 정렬 목록의 해시. `check.mjs` 는 lock 두 개만 읽고 비교 → 다르면 실패 + `npm run notices` 안내. 포기: Cargo.lock 의 dev·빌드 의존만 바뀌어도 다시 만들어야 함(결과 본문은 같음, 머리 줄만).
- `test:scripts` 에 `notices.test.mjs` 추가하고 그 안에서 실제 레포 lock 으로 `check` 를 한 번 돌림(로컬 검사 명령에 들어감).
- CI: **생성은 로컬만**(레지스트리 원본·네트워크가 필요). **검사는 release.yml `verify` 에 한 단계**(`node app/scripts/notices/check.mjs`, 태그의 고지가 낡았으면 빌드 전 실패). ci.yml 은 그대로 → 결정 필요 Q1.

## 5. F24·F25·F29 파일 자리

### F24 정렬 단추
- 새 `editor/AlignButtons.tsx`: 아이콘 단추 3개(`aria-pressed` = 지금 값, 이름 L_ALIGN_*), `role=group aria-label=L_ALIGN`. `EditorToolbar` 의 `QuickFormat`(33~115행, 지금 약 80줄 [실측]) 에서 `굵게` 다음에 놓음 — 함수 80줄 상한 때문에 따로 파일. 꺼짐 조건은 QuickFormat 과 같은 값(글자 요소·AI 작업·폰트 복사 잠금)을 prop 으로.
- 바꾸는 길: `onProp({align})` → `setProp` → 자동 저장(속성 칸과 같은 길). 렌더·core `Align` enum(left·center·right, lowercase) 은 불변 [실측 design.rs 98행].
- 저장 경계: `projects/commands.rs` `projects_save_design(id, design: Box<RawValue>)` → 바이트 상한(`designFileMaxBytes`, 넘으면 E_RANGE — jobs parse 와 같은 규칙) → `serde_json::from_str::<Design>` 실패 E_FORMAT(field `L_FIELD_DESIGN`, 원인에 serde 위치) → 지금 `save_design`. `serde_json` `raw_value` 기능은 이미 켬 [실측 Cargo.toml].

### F25 프로젝트 검색·정렬
| 파일 | 역할 |
|---|---|
| 새 `projects/projectQuery.ts`(+test, 순수) | `filter(items, q)`: trim·대소문자 무시(`toLocaleLowerCase`) 포함, 빈 칸 = 전체. 손상 카드(meta null)는 검색어가 있으면 뺌·없으면 맨 뒤 [제안 M4]. `sortItems(items, key, lang)`: `recent` = 받은 순서(백엔드 updatedAt 최신 순 [실측 projects CLAUDE.md]), `name` = `new Intl.Collator(lang)` → 같으면 updatedAt 최신 순. 정렬 값은 모듈 변수(앱 켜 둔 동안 유지) |
| 새 `projects/ProjectFilter.tsx` + `ProjectFilter.module.css` | 위 막대 검색(`type=search`, `maxLength = limits.projectNameMaxChars` 60)·정렬 `select`·결과 0개 안내(search 아이콘·제목·`검색 지우기` → 칸 비우고 포커스) |
| `projects/ProjectsScreen.tsx`(152) | 검색어 = 컴포넌트 state(떠나면 비움), 정렬 = 모듈 값, 0개 안내와 "프로젝트 없음" 빈 화면 구분 |

### F29 이미지 설명 칸
- `editor/PropsPanel.tsx`(322 [실측]) — 먼저 `useFontApply`·`FontFields`(142~225행)를 새 `editor/FontFields.tsx` 로(editor 안내 "더하기 전에 useFontApply 를 뗌"). 그 뒤 이미지 설명 칸에 `placeholder={L_FIELD_AI_NOTE_HINT}`·아래 12px `I_FIELD_AI_NOTE_HELP`(`id`)·`aria-describedby`(오류 id 와 함께 공백으로).
- `L_FIELD_AI_NOTE` **값 변경**은 그 문구로 찾는 시험(props.test 174~331행 6곳·editor.test 238행 [실측 grep])과 같은 발주에서. `canvas/DesignView.test.tsx` 54행은 메모 값이라 무관 [실측].
- 가이드 ko·en 에 칸 이름 글이 없다 [실측 grep `docs/guide` 0건] → T29.4 는 "고칠 글 없음 확인 + 캡처 다시 찍기(Z9)".

## 6. 문구 키·아이콘·limits

### 6-1. 새 문구 키 (ko / en, 두 파일 끝에 같은 순서 — K0)
- F23: `L_ZOOM` 확대 비율 / Zoom · `L_ZOOM_OUT` 축소 / Zoom out · `L_ZOOM_IN` 확대 / Zoom in · `L_ZOOM_FIT` 맞춤 / Fit · `L_EDITOR_ELEMENTS` 요소 {n}개 / Elements: {n} (`n%` 는 언어 무관 — 코드 `${n}%` [제안])
- F24: `L_ALIGN` 글자 정렬 / Text alignment · `L_ALIGN_LEFT` 왼쪽 정렬 / Align left · `L_ALIGN_CENTER` 가운데 정렬 / Align center · `L_ALIGN_RIGHT` 오른쪽 정렬 / Align right
- F25: `L_PROJECTS_SEARCH` 검색 / Search · `L_PROJECTS_SEARCH_HINT` 이름 일부 / Part of a name · `L_PROJECTS_SORT` 정렬 / Sort · `L_PROJECTS_SORT_RECENT` 최근 수정 순 / Recently modified · `L_PROJECTS_SORT_NAME` 이름 순 / Name · `I_PROJECTS_NO_MATCH` 맞는 프로젝트가 없습니다. / No matching projects. · `L_PROJECTS_SEARCH_CLEAR` 검색 지우기 / Clear search (스킬 `L_SKILL_SEARCH_CLEAR` 는 값이 `검색어 지우기` 라 재사용 안 함 [실측])
- F26: `L_AI_USAGE_SETTINGS` 표시 설정 / Display settings (띠는 기존 `I_AI_PICK_DEFAULT`·`L_GEN_OPEN_SETTINGS` [실측])
- F27: `L_ABOUT_NOTICES` 오픈 소스 고지 / Open source notices · `L_ABOUT_NOTICES_VIEW` 고지 보기 / View notices (닫기 `L_CLOSE`, 묶음 제목 `L_ABOUT_SOURCE` 기존 [실측])
- F28: `L_PRESETS_COUNT` 프리셋 {n}개 / Presets: {n} · `I_PRESETS_SAVED_AT` 프리셋 {n}개, 프리셋을 저장했습니다 {time} / Presets: {n}, saved {time} (키를 이어 붙여 문장을 만들지 않는 규칙 [실측 projects CLAUDE.md] 때문에 한 키)
- F29: `L_FIELD_AI_NOTE_HINT` 예: 크리스마스 트리 사진 / e.g. Photo of a Christmas tree · `I_FIELD_AI_NOTE_HELP` 무엇이 찍힌 사진인지 적어 두면 AI 가 참고합니다. 고칠 내용은 왼쪽 수정 요청에 쓰세요. / Describe the photo so the AI knows what it shows. Write changes in Edit request on the left.
- **값만 바뀜(E1 에서 시험과 함께)**: `L_FIELD_AI_NOTE` → 이미지 내용 (AI 참고용) / Image content (for AI).
- 쓰지 않는 키를 막는 시험은 없다 [실측 catalogs.test.ts 5개 시험] → K0 를 먼저 따로 해도 됨.

### 6-2. 아이콘 (I0)
`minus`(F23)·`search`(F25 0개 안내, 목업 #i-search)·`align-left`·`align-center`·`align-right`(F24) 5개 → 이름 25 → **30**, Icon.test 의 다른 모양 수 24 → **29**(spark 만 generate 와 같음), 칠함은 stop 만 그대로.

### 6-3. limits (L0)
`noticesMaxBytes: 4194304` 하나(`shared/limits.json`·`crates/core/src/limits.rs`(243 [실측])·`limits_tests.rs`, TS 는 JSON 을 그대로 import 해 수정 없음 [실측 domain/limits.ts]). 검색어 상한은 기존 `projectNameMaxChars`.

## 7. 350줄(CSS 300·컴포넌트 80) 넘을 듯한 파일 — 사전 분할
| 파일 | 지금 [실측 wc] | 조치 |
|---|---|---|
| `editor/PropsPanel.tsx` | 322 | E0(med) — `useFontApply`·`FontFields` → `FontFields.tsx`(약 85줄 이동) |
| `editor/Editor.module.css` | 281 | 확대 단추 CSS 는 새 `Zoom.module.css`, `.stage` 는 2~3줄만 |
| `editor/EditorToolbar.tsx` `QuickFormat` | 함수 약 80줄 | 정렬은 새 `AlignButtons.tsx` |
| `editor/EditorScreen.tsx` | 267 | `useFitScale`(17줄)을 `useZoom.ts` 로 빼고 자리 2개 더함 → 약 260 [추정] |
| `shell/AppFrame.tsx` 컴포넌트 | 78/80 | SL0(med) — 상태줄 조립(SaveStatus·업데이트 실패·UsageStatus·ConnBadge)을 새 `shell/FrameStatus.tsx` 로 |
| `projects/Projects.module.css` | 256 | 검색 막대 CSS 는 새 `ProjectFilter.module.css` |
| `settings/` 폴더 | 운영 파일 29 [실측] | `NoticesDialog.tsx` 로 30 — 안내 "30 넘으면 하위 폴더" 경계. 다음 새 파일부터 하위 폴더 |
| 시험: `shell/AppFrame.test.tsx` 479 · `editor/editor.test.tsx` 432 · `projects/commands_tests.rs` 428 · `projects/projects.test.tsx` 323 | — | 새 시험은 새 파일(`ui/statusSlot.test.tsx`·`shell/usageLink.test.tsx`·`editor/zoom.test.tsx`·`projects/search.test.tsx`). commands_tests.rs 는 +25 줄이라 그대로 |

## 8. 바뀌는 안내 파일 (메인이 씀 — 목록만)
- `app/src/ui/CLAUDE.md` — `statusSlot` 공개 진입점·의존 `react-dom`·아이콘 30개
- `app/src/shell/CLAUDE.md` — 상태줄 자리 2개·`FrameStatus.tsx`·`openSettings("usage")`·SettingsWindow `focus`
- `app/src/features/CLAUDE.md` — 화면이 상태줄에 넣는 길(`ui/statusSlot`), settings 공개 `aiLead`
- `app/src/features/editor/CLAUDE.md` — "확대·축소·정렬 버튼 없음" 줄 삭제, 파일 표(zoomRules·useZoom·ZoomBar·AlignButtons·FontFields), PropsPanel 줄 수
- `app/src/features/projects/CLAUDE.md` — projectQuery·ProjectFilter, 정렬 유지 규칙
- `app/src/features/presets/CLAUDE.md` — 상태줄 `프리셋 n개`·저장 알림(PresetStatus), 규칙 줄 "저장 상태줄 넣지 않음" 정리
- `app/src/features/settings/CLAUDE.md` — aiLead·NoticesDialog·usage 링크, 파일 수 30
- `app/src/features/home/CLAUDE.md` — 띠, 의존 settings(index)
- `app/src-tauri/CLAUDE.md`(파일 표에 `notices.rs`·명령 `app_notices`) · `app/src-tauri/src/projects/CLAUDE.md`(save_design RawValue·E_FORMAT)
- `app/CLAUDE.md` — `scripts/notices/`·`npm run notices`·test:scripts 목록
- `.github/CLAUDE.md` — Q1 이 권장이면 release verify 단계
- 문서(documenter): `docs/design/ui.md` 164·167행·상태줄 자리 · `docs/structure.md`(scripts/notices·notices.rs·ui statusSlot) · `docs/spec/popeditor.md` F8 183행·이미지 설명 칸 이름 · `docs/third-party-notices.md`(앱 고지 원천이 영어 파일과 짝이라는 한 줄)

## 9. 발주 표
열: 이름 · Files(수정·새, ≤5) · T · 앞. `med` = 기계적(effort medium). 같은 파일을 쓰는 발주는 순차.

### 선행·공용
| 이름 | Files | T | 앞 |
|---|---|---|---|
| W0 documenter | docs/design/ui.md · docs/structure.md | 준비(편집기 상태줄·도구 줄 순서·상태줄 자리·고지) | — |
| K0 med | shared/messages.ko.json · messages.en.json | T14.1(§6-1 새 키 전부, 값 변경 제외) | — |
| I0 med | ui/Icon.tsx · ui/Icon.test.tsx | 준비(아이콘 5개, 30·29) | — |
| L0 med | shared/limits.json · crates/core/src/limits.rs · crates/core/src/limits_tests.rs | 준비(`noticesMaxBytes`) | — |
| SL0 med | shell/AppFrame.tsx · 새 shell/FrameStatus.tsx | 준비(상태줄 조립 옮김, shell 시험 그대로) | — |
| SL1 | 새 ui/statusSlot.tsx · 새 ui/statusSlot.test.tsx · shell/StatusBar.tsx(자리 span 2개 — `useStatusTarget`) · shell/StatusBar.module.css · shell/AppFrame.tsx(`<StatusSlots>` 로 감쌈) | 준비(자리 계약: 왼쪽·오른쪽에 넣으면 보임·언마운트면 사라짐·host 없으면 안 그림) | SL0 |

### F23
| 이름 | Files | T | 앞 |
|---|---|---|---|
| Z1 | 새 editor/zoomRules.ts · 새 editor/zoomRules.test.ts | T23.1(규칙 — −/+ 10·끝 붙임·맞춤 값 범위 밖) | — |
| Z2 | 새 editor/useZoom.ts · 새 editor/ZoomBar.tsx · 새 editor/Zoom.module.css · editor/EditorScreen.tsx · 새 editor/zoom.test.tsx | T23.2(맞춤 복귀·칸 크기 변화)·T23.4(다시 들어오면 맞춤) | Z1·SL1·K0·I0 |
| Z3 | editor/useZoom.ts · editor/Editor.module.css · editor/zoom.test.tsx | T23.3(스크롤 생김·배율 2 끌기 좌표 정수 같은 값) | Z2 |
| Z4 | editor/EditorScreen.tsx · 새 editor/status.test.tsx | T23.5(`요소 n개` 더하기·지우기) | Z2 |
| Z5 | editor/zoom.test.tsx · src/test/keyboard.test.tsx | T23.6(키보드·두 언어) | Z3 |

### F24
| 이름 | Files | T | 앞 |
|---|---|---|---|
| A1 | projects/commands.rs · projects/commands_tests.rs | T24.5(저장 경계 `justify` E_FORMAT, 바이트 상한 E_RANGE) | — |
| A2 | 새 editor/AlignButtons.tsx · editor/EditorToolbar.tsx · editor/Editor.module.css · editor/toolbar.test.tsx | T24.1·T24.3·T24.4(aria-pressed·꺼짐) | I0·K0·Z3(Editor.module.css) |
| A3 | editor/toolbar.test.tsx · editor/autosave.test.ts | T24.2(누르면 align 이 setProp·자동 저장 값에 — 출력은 render 기존 시험) | A2 |

### F25
| 이름 | Files | T | 앞 |
|---|---|---|---|
| P1 | 새 projects/projectQuery.ts · 새 projects/projectQuery.test.ts | T25.1·T25.2 | — |
| P2 | projects/ProjectsScreen.tsx · 새 projects/ProjectFilter.tsx · 새 projects/ProjectFilter.module.css · 새 projects/search.test.tsx | T25.3(0개 안내·지우기 포커스) | P1·K0·I0 |
| P3 | projects/projectQuery.ts · projects/ProjectsScreen.tsx · projects/search.test.tsx · src/test/keyboard.test.tsx | T25.4·T25.5(정렬 유지·검색어 비움·두 언어·키보드) | P2·Z5(keyboard.test) |

### F26
| 이름 | Files | T | 앞 |
|---|---|---|---|
| N1 | 새 settings/aiLead.ts · 새 settings/aiLead.test.ts · settings/ConnBadge.tsx · settings/index.ts | T26.1(조건 규칙 — 배지와 한 원천, 배지 시험 그대로) | — |
| N2 | home/HomeScreen.tsx · home/Home.module.css · home/HomeScreen.test.tsx | T26.1(화면)·T26.2 | N1·K0 |
| N3 | shell/useSettingsWindow.ts · settings/SettingsWindow.tsx · settings/usage/UsageSettings.tsx · settings/SettingsWindow.test.tsx · src/test/setup.ts | T26.3(설정 쪽 — AI 절·사용량 묶음 스크롤·제목 포커스) | — |
| N4 | settings/usage/UsagePopup.tsx · usage/UsageBar.tsx · usage/UsageStatus.tsx · usage/Usage.module.css · usage/UsageStatus.test.tsx | T26.3(팝업 쪽 — 링크 누르면 닫힘·콜백) | K0 |
| N5 | shell/FrameStatus.tsx · shell/AppFrame.tsx(SettingsWindow 에 `focus` 넘김 한 줄) · 새 shell/usageLink.test.tsx | T26.3(이어짐)·T26.4(키보드·두 언어) | N3·N4·SL1 |

### F27
| 이름 | Files | T | 앞 |
|---|---|---|---|
| G1 | 새 scripts/notices/rules.mjs · 새 scripts/notices/notices.test.mjs · package.json | T27.2(규칙 — 운영 전부·개발 0·proc-macro·빌드·레포 크레이트 제외·못 찾으면 실패·묶기) | — |
| G2 | 새 scripts/notices/generate.mjs · 새 scripts/notices/overrides.json · 새 scripts/notices/app-assets.en.txt · package.json · 새 src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt | T27.4(로고·폰트 포함)·T27.2(실제 생성 빠짐 0) | G1·Q2 |
| G3 | 새 scripts/notices/check.mjs · scripts/notices/notices.test.mjs · package.json | T27.3(lock 어긋나면 실패) | G2 |
| G4 | 새 src-tauri/src/notices.rs · src-tauri/src/lib.rs · src-tauri/src/handlers.rs · src/ipc/index.ts · src/ipc/ipc.test.ts | T27.5(백엔드 — 크기 초과 E_FILE_SIZE·빈 값/UTF-8 아님 E_FILE_BROKEN·묶인 파일 ≤ 상한) | L0·G2 |
| G5 | 새 settings/NoticesDialog.tsx · settings/AboutSection.tsx · settings/Sections.module.css · 새 settings/notices.test.tsx | T27.1·T27.5(화면 — 오류 줄·창 안 엶) | G4·K0 |
| G6 | .github/workflows/release.yml | T27.3(릴리스 verify 단계) | G3·Q1 |

### F28
| 이름 | Files | T | 앞 |
|---|---|---|---|
| R1 | presets/PresetsScreen.tsx · 새 presets/PresetStatus.tsx · 새 presets/status.test.tsx | T28.1·T28.2(개수·저장 뒤 글·시각, 실패면 그대로) | SL1·K0 |
| R2 | presets/status.test.tsx · presets/PresetsScreen.tsx | T28.3(떠나면 비움·두 언어) | R1 |

### F29
| 이름 | Files | T | 앞 |
|---|---|---|---|
| E0 med | editor/PropsPanel.tsx · 새 editor/FontFields.tsx | 준비(옮김, props·toolbar 시험 그대로) | — |
| E1 | editor/PropsPanel.tsx · shared/messages.ko.json · shared/messages.en.json · editor/props.test.tsx · editor/editor.test.tsx | T29.1·T29.2·T29.3 | E0·K0 |
| E2 documenter | docs/spec/popeditor.md | T29.4(명세 칸 이름, 가이드 글은 고칠 곳 0 [실측]) | E1 |

### 마감
| 이름 | Files | T | 앞 |
|---|---|---|---|
| Z9 runner | (쓰기 없음) `guide:shots`·en 1024×700 편집기·프리셋 상태줄 잘림 확인·`npm run notices` 다시 돌려 차이 0 | T21.6 재확인·T29.4(캡처) | 모든 화면 발주 |

### 병렬·공유 파일
- 바로 시작 가능(서로 파일 안 겹침): W0 · K0 · I0 · L0 · SL0 · Z1 · A1 · P1 · N1 · N3 · G1 · E0.
- 공유 파일: `editor/EditorScreen.tsx`(Z2·Z4) · `editor/Editor.module.css`(Z3·A2) · `editor/toolbar.test.tsx`(A2·A3) · `shared/messages.*`(K0·E1) · `package.json`(G1·G2·G3) · `src/test/keyboard.test.tsx`(Z5·P3) · `shell/FrameStatus.tsx`(SL0·N5) · `shell/AppFrame.tsx`(SL0·SL1·N5) · `editor/PropsPanel.tsx`(E0·E1) · `projects/ProjectsScreen.tsx`(P2·P3) — 같은 때 두 발주에 주지 않는다.

## 10. 메인 결정 후보 (사용자에게 묻지 않아도 되는 것, 권장)
- M1 `SaveStatus` 는 지금처럼 모든 화면 상태줄에(불변). 포기: 편집기를 다녀온 뒤 프리셋 화면 왼쪽에 `자동 저장됨` 이 앞에 남음(목업과 다름). 대안: 편집기 왼쪽 자리로 옮김 — 떠날 때 마지막 저장 실패가 다른 화면에서 안 보임(F10 표시 변화).
- M2 고지에 라이선스 파일을 모두 넣음(MIT·Apache 둘 다). 포기: 약 1MB. 대안 OR 식에서 하나만 고르기 — 고르는 규칙·시험이 늘어남.
- M3 고지 파일은 `include_bytes!`(§4-2) → F27 예시 "고지 파일 없음 → 오류 줄" 을 "빈 값·깨진 글 → 오류 줄(파일 없음은 빌드 실패)" 로 바꿈.
- M4 손상 프로젝트 카드: 검색어가 있으면 숨김, 정렬은 늘 맨 뒤.
- M5 proc-macro 크레이트는 고지에서 뺌(바이너리에 안 들어감 — 명세 "앱 바이너리에 들어가는" 그대로). 넣으면 Windows +39·Linux +47 [실측].
- M6 `n%` 는 문구 키 없이 코드에서 만듦(언어 무관).

## 11. 결정 필요 (사용자)
- **Q1 고지 검사를 CI 에 넣을지** — 권장: **release.yml `verify` 에 검사 한 단계만**(lock 지문 비교, 몇 초, 태그의 고지가 낡았으면 빌드 전에 실패) / ci.yml 에도 넣음(수동 실행 때마다 확인) / CI 에는 넣지 않고 로컬 `test:scripts` 만. 생성은 어느 안이든 로컬.
- **Q2 라이선스 파일이 없는 `dlopen2`(MIT) 원문** — 권장: **그 크레이트 저장소의 LICENSE 원문을 받아 `app/scripts/notices/texts/` 에 커밋**(저작권 줄 그대로) / Cargo.toml 저자 이름으로 MIT 표준 원문을 채움(저작권 줄이 원본과 다를 수 있음) / 그 크레이트 이름·식만 적고 원문 칸 비움(명세 "빈 칸으로 넘어가지 않음" 과 충돌 — 명세 변경 필요).

## 12. 손대지 않아도 되는 것
- `Stage.tsx`·`useStagePointer.ts`·`geometry.ts`(배율로 나눠 정수 — 이미 됨) · canvas · render 정렬 규칙·core `Align` · `ui/nav.ts` `ScreenProps` · `ConnBadge` 표시(분기만 aiLead 로) · 설정 창 절 순서 · `UsagePopup` 내용 · `tauri.conf.json`(권장안이면) · jobs·export·assets · 프리셋 저장 동작·오류 자리 · `useAutosave`.

## 13. [모름]
- `dlopen2` 원문의 위치(크레이트 안에 없음 [실측]).
- 200% 큰 시안의 웹뷰 그리기 비용, 1MB `<pre>` 를 Modal 에 넣었을 때 WebView2·WebKitGTK 반응 속도(미실측).
- `margin:auto` 가운데 정렬이 두 웹뷰에서 넘칠 때 앞쪽부터 스크롤되는지 — 표준 동작으로 보나 미확인 [추정].
- Tauri 타입 인자 역직렬화 실패의 화면 코드가 `E_IPC` 라는 것은 invoke.ts 매핑에서 추론 — 실제 호출로 확인하지 않음 [추정].
