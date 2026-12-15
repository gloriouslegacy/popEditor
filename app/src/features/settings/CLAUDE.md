# app/src/features/settings — 큰 설정 창(AI·스킬·일반·정보) · 연결 칩 · AI 사용량 (F13) · 스킬 칩 (F15)
역할: 설정 창(왼쪽 절 목록 AI·스킬·일반·정보)·AI 절(구독·API 키·OpenRouter 카드·사용량 묶음)·스킬 절(`skills/`)·일반 절·정보 절·상태줄 배지(ConnBadge 구독 3점)·상태줄 사용량 묶음. 생성·편집기가 쓰는 연결 칩은 `chip/`, 스킬 칩은 `skillPick/`(각자 안내 파일). 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2(키 규칙, 화면 줄은 F12 가 대체)·F7·F12(234줄 설정 창, 238줄~ 카드 표, 269줄 화면 세부)·F13·F14(화면 언어 줄)·F15(스킬) · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md F3~F10 · docs/nav-drafts/s55-review.md S-4·S-7 · docs/nav-drafts/s56-structure.md §4·§5 · docs/nav-drafts/s56-review.md §6 · 목업 prototype/settings-general.html·settings-ai.html·settings-skills.html·skill-pick.html·usage-bar.html(참고만)
공개 진입점(`index.ts` 만, 밖에서 쓰는 것만 둔다): `SettingsWindow`(`section?` 기본 ai — ai·skills·general·about, `onUpdateFound` 필수) · `ConnBadge` · `UsageStatus` · `loadAiOverview` · `useAiOverview` · `useGeneral`·`setGeneral` · `refreshUsageOf(id)` · chip `ConnChip`·`ConnValue`(타입)·`autoTarget`·`requestChoice`·`providerError(ov, provider, auto)` · skillPick `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`(+ `useSkillTrigger`·`skillComboProps` 는 SkillPick.test 만)
의존
- 들어오는 것: shell(배지·사용량 묶음·설정 창·일반 항목·autoUpdate·language)·generate(index: 칩·규칙·providerError·스킬 칩)·editor(index: 칩·규칙·providerError·useGeneral·스킬 칩)
- 나가는 것: ipc(`settings`·`skills`·`app.version`·`update.check`), ui(메시지·Modal·Icon·focusTrap), 하위 chip·skills·skillPick(index 재수출만, SettingsWindow 는 SkillsSection 직접)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore·loginStore import(순환), 카드 파일끼리 순환(공용은 cardKit·connText·ModelPick), chip → 카드 파일 import, skills → skillPick import
| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·`ui/focusTrap` 으로 Tab·Esc — 안쪽 확인창이 열리면 그쪽만·연 요소로 복귀)·왼쪽 `nav` 절 목록(`aria-current`, AI·스킬·일반·정보)·절 본문. 열 때마다 시작 절부터 |
| AiSection.tsx(+test) · Settings.module.css | AI 절: 소개 + `다시 확인` → `구독으로 연결`(SubCard 3장) → `API 키`(KeyCard 3장 + 저장 안내) → `무료로 써 보기 (OpenRouter)`(FreeCard) → 사용량 묶음. Settings.module.css 는 ConnBadge(.dot·lamp 5색 .gray=`--field`·.blue·.green·.yellow·.red)·UsageSettings(.err·.sub)도 씀 |
| SubCard.tsx(+module.css·test) | 구독 카드(T12.13 상태 9종, 점 색 = 백엔드 lamp): 순서·로그인·취소(starting 동안 막음)·주소 열기·복사·코드 칸+`코드 보내기`(원문은 입력 state 에만)·다른 계정·로그아웃(Modal 확인창, Esc 는 확인창만)·쓰지 않음·ModelPick(`listFailed={false}`). 로그인 중 다른 카드 막음. `cardText`(params.card 우선 — 로그인 실패·창 못 엶·확인 실패) export. module.css 는 세 카드 공용 |
| KeyCard.tsx(+test) · FreeCard.tsx · ModelPick.tsx · cardKit.ts | API 키 카드(비제어 password 입력, 끝 4자리, 자리 삭제 확인, `잠금 풀기`)·OpenRouter 카드(연결 = `conn.direct`·취소·연결 해제, 끝 4자리 없음, 잠기면 `잠금 풀기`) / 연결별 모델·강도 칸 하나(F2·F12, 값은 모델 ID): cli 면 `CLI 기본값`(""→null 저장, T2.9) + 카탈로그, http 면 null = 첫 모델, 바로 저장·실패 원복 / 공용 `CardProps`·`actName`·`takeError`. keyLocked 면 모든 키·OpenRouter 조작 막음(T12.16) |
| chip/ · skills/ · skillPick/ | 연결 칩·팝업·고르기 규칙·providerError / 스킬 절·목록 상태·폼 규칙 / 스킬 칩 규칙·훅·팝업·입력칸 배선 — 세부는 각 폴더 `CLAUDE.md` |
| GeneralSection.tsx · AboutSection.tsx(+test) · Sections.module.css · sections.test.tsx | 일반 절(테마 → 화면 언어(시스템 설정·한국어·English, 실패 → E_SAVE·되돌림, T14.7) → 글자 크기 → 맞춤법, 같은 `Choice`·`useGeneralSave`) · 정보 절(버전·자동 확인·`지금 확인`·오픈 소스, 버전 글은 값·`AppError` 를 담고 그릴 때 format — 언어 전환 즉시, T14.3). 공용 `useGeneralSave`·`Switch` |
| aiStore.ts · loginStore.ts(+test) · keyInput.ts · generalStore.ts | AI 공유 상태: move(SubId)·setEnabled·setModel(conns 낙관)·logout·saveKey·removeKey·unlockKeys·replaceOverview·reload(실패 원복) / 앱 전체 로그인 하나(`start`·`cancel`·`submitCode`·`useLogin()`, 끝 이벤트 4종·회차 번호, 10분 제한은 백엔드 timedOut) / `validateKey`(field `L_FIELD_API_KEY`) / 일반 항목 값 |
| connText.ts(+test) | 연결·상태 글자 키 단일 원천(순수, 글자 키 규칙이 바뀔 때, chip·ConnBadge 도 씀): `connName`·`shortName`·`subStateKey`·`statusKey`·`effortKey`·`modelLabel`(select 값 ID)·`modelShort`(choice.shorts, 없으면 ID) |
| ConnBadge.tsx | 배지: `connBadge.state` 글자(`AI: <자동 대상>`·없음·확인 중) + 구독 3점(점은 aria-hidden, `<이름> <카드 상태>` 글자가 버튼 이름에) |
| usage/ (usageStore·view·UsageStatus·UsageBar·UsagePopup·ProviderLogo·UsageSettings) | 사용량 공유 상태·표시 계산 / 상태줄 묶음·팝업·링크 줄·로고 / AI 절 `사용량` 묶음 |
규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답(새 칸 conns·auto·connBadge 만)을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로(chip 의 connChoice·providerError). 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키·로그인 코드 원문은 입력 칸 state 에만(로그·오류·DOM 속성 금지), 키 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 카탈로그 키만(`L_AI_*`·`L_SUB_*`·`L_CONN_*`·`L_SETTINGS_*`·`L_GENERAL_*`·`L_LANG_*`·`L_ABOUT_*`·`L_SKILL_*`·`I_SKILL_*`·`I_UPDATE_*`), 연결·상태·강도 키 조립은 connText 에서만. 백엔드 오류 params 의 provider·card·field 는 키(`L_CONN_*`·`L_FIELD_*` 등)라 반드시 format 으로 보인다. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만. 파일이 30개를 넘으면 하위 폴더
테스트: `npm test -- features/settings` · `npm test -- shell` — T2.6 대체·T2.8·T2.9·T12.4·T12.13(SubCard·배지·CLI 로그인 실패 카드)·T12.15·T12.16·T12.11·T12.24·T1.11·T13.x·T14.5(KeyCard field 키)·T14.7(언어 줄)·T14.3(정보 절 언어 전환)·T15.x(skills·skillPick 안내 파일) · connText 키 규칙 · chip 시험은 chip/CLAUDE.md · 고정값 `ipc/overview.testkit`(`makeOverview`·`subConn`·`subConns`)
