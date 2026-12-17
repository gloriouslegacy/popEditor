# app/src/features/settings — 큰 설정 창(AI·스킬·일반·정보) · AI 고르기 · AI 사용량 (F13) · 스킬 칩 (F15)
역할: 설정 창(왼쪽 절 목록 AI·스킬·일반·정보)·AI 절(기본 AI·구독·API 키·OpenRouter 카드·사용량 묶음)·스킬 절(`skills/`)·일반 절·정보 절·상태줄 배지(ConnBadge)·상태줄 사용량 묶음. 생성·편집기가 쓰는 AI 고르기는 `chip/`(AiPick), 스킬 칩은 `skillPick/`(각자 안내 파일). 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2(65·66행 CLI 모델 목록)·F7·F12(설정 창·카드 표·배지)·F13·F14·F15 · docs/spec/v020.md F18·F21(T21.2·T21.14)·F22 · docs/design/ui.md `v0.2.0 화면 배치` 설정 · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md · s56-structure.md §4·§5 · s8-structure.md §2-2·§11 · 목업 prototype/v2-settings-*.html(참고만)
공개 진입점(`index.ts` 만, 밖에서 쓰는 것만): `SettingsWindow`(`section?` 기본 ai — ai·skills·general·about, `onUpdateFound` 필수) · `ConnBadge` · `UsageStatus` · `loadAiOverview` · `useAiOverview` · `useGeneral`·`setGeneral` · `refreshUsageOf(id)` · chip `AiPick`·`ConnValue`(타입)·`requestChoice`·`providerError(ov, provider)` · skillPick `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`(+ `useSkillTrigger`·`skillComboProps` 는 SkillPick.test 만)
의존
- 들어오는 것: shell(배지·사용량 묶음·설정 창·일반 항목·autoUpdate·language)·generate·editor(index: AiPick·규칙·providerError·useGeneral·스킬 칩)
- 나가는 것: ipc(`settings`·`skills`·`app.version`·`update.check`), ui(메시지·Modal·Icon·focusTrap·useMenuButton), 하위 chip·skills·skillPick(index 재수출만, SettingsWindow 는 SkillsSection 직접)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore·loginStore import(순환), 카드 파일끼리 순환(공용은 cardKit·connText·ModelPick·modelRules·subActions), chip → 카드 파일 import, skills → skillPick import
| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·`ui/focusTrap` — 안쪽 확인창이 열리면 그쪽만·연 요소로 복귀)·왼쪽 `nav` 절 목록(`aria-current`)·절 본문. 열 때마다 시작 절부터 |
| AiSection.tsx(+test) · DefaultAiPick.tsx · Settings.module.css | AI 절: 열 때 `refreshModels()` · `기본 AI`(DefaultAiPick: 쓸 수 있는 연결 + 지금 값만, 바로 `setDefault`·실패 원복, 못 쓰는 값은 상태 글자, 키·OpenRouter 면 요금 안내 한 줄, F22) → `구독으로 연결`(SubCard 3장, 순서 claude·codex·agy 고정) → `API 키`(KeyCard 3장) → `무료로 써 보기`(FreeCard) → 사용량 묶음 |
| SubCard.tsx(+module.css·test·menu.test) · subActions.ts(+test) | 구독 카드 한 줄(T21.14): 점·이름·상태·주 버튼 하나 + `⋯` 메뉴(다른 계정·로그아웃·다시 확인·쓰지 않음/쓰기 — `subActions` 순수 표, 상태 9종), 로그인 진행(주소 열기·복사·코드 칸+`코드 보내기`, 원문은 입력 state 에만)·로그아웃 확인·ModelPick. 로그인 중 다른 카드 막음. `cardText` export. SubCard.module.css 는 세 카드·`.def`·`.need`·`.warn`·`.ask` 공용 |
| KeyCard.tsx(+test) · keyDelete.test.tsx · FreeCard.tsx · ModelPick.tsx · cardKit.ts | API 키 카드 한 줄(비제어 password 입력, 끝 4자리, `⋯` → `키 삭제…` → 카드 안 확인 `.ask`, `잠금 풀기`)·OpenRouter 카드(연결 = `conn.direct`·연결 해제) / 모델·강도 칸(F18): cli 면 `choice.cliDefault` 일 때만 `CLI 기본값`, 강도 = `effortsFor`, 모델을 바꾸면 `fitEffort` 로 맞춘 강도와 함께 `setModel` 한 번(T18.3) / 공용 `CardProps`·`actName`·`takeError`. keyLocked 면 모든 키·OpenRouter 조작 막음(T12.16) |
| modelRules.ts(+test) | 순수 강도 규칙(F18): `effortsFor(choice, model)`·`fitEffort(levels, effort)`(백엔드 `ai::model::lowered` 와 같은 낮춤, 빈 목록 → null, null → `medium` 에서 낮춤). chip 의 ModelMenu 도 씀 |
| chip/ · skills/ · skillPick/ | AI 고르기·연결 규칙·providerError / 스킬 절 / 스킬 칩 — 세부는 각 폴더 `CLAUDE.md` |
| GeneralSection.tsx · AboutSection.tsx(+test) · Sections.module.css · sections.test.tsx | 일반 절 묶음(모양: 테마 시스템·라이트·다크 → 화면 언어 select(실패 → E_SAVE·되돌림, T14.7) / AI 창: 글자 크기 → 맞춤법 검사) · 정보 절(버전·새 버전 글·자동 확인·`지금 확인`·소스 코드, 버전 글은 값·`AppError` 를 담고 그릴 때 format, T14.3). GeneralSection 이 공용 `useGeneralSave`·`Switch`·`Group` export(AboutSection 이 씀) |
| aiStore.ts · loginStore.ts(+test) · keyInput.ts · generalStore.ts | AI 공유 상태: setEnabled·setDefault·setModel(conns 낙관)·logout·saveKey·removeKey·unlockKeys·replaceOverview·reload(실패 원복)·`refreshModels()`(http·agy·codex 중 `direct` 만 병렬, 진행 중·60초 안 건너뜀) / 앱 전체 로그인 하나(`start`·`cancel`·`submitCode`·`useLogin()`) / `validateKey`(field `L_FIELD_API_KEY`) / 일반 항목 값. 순서 바꾸기(move·setOrder)는 F22 로 지움 |
| connText.ts(+test) | 연결·상태 글자 키 단일 원천: `connName`·`shortName`·`subStateKey`·`statusKey`·`effortKey`·`modelLabel`·`modelShort` |
| ConnBadge.tsx(+module.css·test) | 배지: `기본 AI: <짧은 이름>`(기본 AI 가 있을 때) + 연결된 것만 점 / 연결은 있는데 기본 AI 없음 → `L_AI_NO_DEFAULT` / 하나도 없으면 `AI 연결 안 됨` 버튼(설정 AI 절) / 확인 중 `AI: 확인 중` |
| usage/ | 사용량 공유 상태·표시 계산 / 상태줄 묶음·팝업·로고 / AI 절 `사용량` 묶음 |
규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로. 자동 고르기 없음(F22) — 기본 AI 가 못 쓰게 돼도 다른 연결로 바꾸지 않는다. 강도 선택지는 `modelRules.effortsFor` 로만
- 키·로그인 코드 원문은 입력 칸 state 에만(로그·오류·DOM 속성 금지), 키 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 키 등록·삭제를 막는다. 사용량 조회는 연결마다 따로, 실패해도 그 연결 표시만
- 문구는 카탈로그 키만, 연결·상태·강도 키 조립은 connText 에서만. 백엔드 오류 params 의 provider·card·field 는 키라 반드시 format. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만. 묶음 제목 16(ui.md). 파일이 30개를 넘으면 하위 폴더(지금 근접 — 새 파일은 하위 폴더 먼저 검토)
테스트: `npm test -- features/settings` · `npm test -- shell` — T2.8·T2.9·T12.4·T12.13·T12.27(배지)·T12.15·T12.16·T12.11·T12.24·T13.x·T14.3·T14.5·T14.7·T15.x · T18.3 · T21.2(AiSection 묶음 순서·sections)·T21.14(SubCard.menu) · T22.1·T22.4(DefaultAiPick·배지) · connText · chip 시험은 chip/CLAUDE.md · 고정값 `ipc/overview.testkit`
