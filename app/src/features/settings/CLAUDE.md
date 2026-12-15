# app/src/features/settings — 큰 설정 창(AI·일반·정보) · 연결 칩 · AI 사용량 (F13)
역할: 설정 창(왼쪽 절 목록 AI·일반·정보, 스킬 절은 단계 5.6)·AI 절(구독·API 키·OpenRouter 카드·사용량 묶음)·일반 절·정보 절·상태줄 배지(ConnBadge 구독 3점)·상태줄 사용량 묶음·생성·편집기가 쓰는 연결 칩·팝업·연결 고르기 순수 규칙. 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2(키 규칙, 화면 줄은 F12 가 대체)·F4·F5(113줄 자동 전환 없음)·F7·F12(234줄 설정 창, 235줄 칩, 238줄~ 카드 표, 269줄 화면 세부)·F13 · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md F3~F10 · docs/nav-drafts/s55-review.md S-4·S-7 · 목업 prototype/settings-general.html·settings-ai.html·connect-flows.html·usage-bar.html(참고만)
공개 진입점(`index.ts` 만): `SettingsWindow`(`section?` 기본 ai, `onUpdateFound` 필수) · `ConnBadge` · `UsageStatus` · `loadAiOverview` · `useAiOverview`·`statusKey(ConnRow)` · `ConnChip`·`ConnPopover`·`ConnValue{pick, model, effort}` · `usableGroups`·`autoTarget`·`defaultPick`·`requestChoice`·`ConnGroup`·`ConnPick` · `providerError(ov, provider, auto)` · `refreshUsageOf(id)` · `useGeneral`·`setGeneral`

의존
- 들어오는 것: shell(배지·사용량 묶음·설정 창·일반 항목·autoUpdate)·generate(index: 칩·규칙·providerError)·editor(index: 칩·규칙·providerError·useGeneral)
- 나가는 것: ipc(`settings`·`app.version`·`update.check`), ui(메시지·Modal·Icon)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore·loginStore import(순환), 카드 파일끼리 순환(공용은 cardKit·connText·ModelPick)

| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·Esc·포커스 가두기·연 요소로 복귀)·왼쪽 `nav` 절 목록(`aria-current`)·절 본문. 열 때마다 시작 절부터 |
| AiSection.tsx(+test) · Settings.module.css | AI 절: 소개 + `다시 확인` → `구독으로 연결`(SubCard 3장) → `API 키`(KeyCard 3장 + 저장 안내) → `무료로 써 보기 (OpenRouter)`(FreeCard) → 사용량 묶음. Settings.module.css 는 ConnBadge(.dot·lamp 5색 .gray=`--field`·.blue·.green·.yellow·.red)·UsageSettings(.err·.sub)도 씀 |
| SubCard.tsx(+module.css·test) | 구독 카드(T12.13 상태 9종, 점 색 = 백엔드 lamp): 순서·로그인·취소(starting 동안 막음)·주소 열기·복사·코드 칸+`코드 보내기`(원문은 입력 state 에만)·다른 계정·로그아웃(Modal 확인창, Esc 는 확인창만)·쓰지 않음·ModelPick(`listFailed={false}`). 로그인 중 다른 카드 막음. `cardText`(params.card 우선 — 로그인 실패·창 못 엶·확인 실패) export. module.css 는 세 카드 공용 |
| KeyCard.tsx(+test) · FreeCard.tsx · ModelPick.tsx · cardKit.ts | API 키 카드(비제어 password 입력, 끝 4자리, 자리 삭제 확인, `잠금 풀기`)·OpenRouter 카드(연결·취소·연결 해제, 끝 4자리 없음, 잠기면 `잠금 풀기`) / 연결별 모델·강도 칸 하나(F2·F12, 값은 모델 ID): cli 면 `CLI 기본값`(""→null 저장, T2.9) + 카탈로그, http 면 null = 첫 모델, 바로 저장·실패 원복 / 공용 `CardProps`·`actName`·`takeError`. keyLocked 면 모든 키·OpenRouter 조작 막음(T12.16) |
| ConnChip.tsx · ConnPopover.tsx(+test) · Chip.module.css | 연결 칩(T12.12 화면, F12 235줄): `<짧은 이름|자동> · <모델 짧은 이름>`(자동이면 자동 대상 모델, 확인 중이면 `확인 중…` 꺼짐, 없으면 E_NO_PROVIDER). `fitValue`: 값이 null 일 때만 defaultPick(T7.9), 직접 고른 연결은 못 쓰게 돼도 유지(T5.11 — 막기·문구는 부른 쪽 providerError), 모델·강도만 목록에서 사라지면 null. `popoverFill` 이면 팝업이 부른 쪽 위치 기준 상자 폭(기본은 칩 왼쪽 320px). 팝업: 자동 줄 → usableGroups 묶음별(기본 모델 줄 → 모델 줄 `짧은 이름 + 회색 ID .modelId`, 같으면 ID 생략) → 지원 강도 버튼 → `모델 관리…` 콜백 → 안내 3종. ↑↓ 는 목록 줄만, Esc·바깥 클릭 닫고 칩으로 포커스 |
| GeneralSection.tsx · AboutSection.tsx · Sections.module.css · sections.test.tsx | 일반 절(테마·글자 크기·맞춤법) · 정보 절(버전·자동 확인·`지금 확인`·오픈 소스). 공용 `useGeneralSave`·`Switch` |
| aiStore.ts · loginStore.ts(+test) · keyInput.ts · generalStore.ts | AI 공유 상태: move(SubId)·setEnabled·setModel(conns 낙관)·logout·saveKey·removeKey·unlockKeys·replaceOverview·reload(실패 원복) / 앱 전체 로그인 하나(`start`·`cancel`·`submitCode`·`useLogin()`, 끝 이벤트 4종·회차 번호, 10분 제한은 백엔드 timedOut) / `validateKey` / 일반 항목 값 |
| connChoice.ts · connText.ts(+test) | 연결 고르기 순수 규칙(T12.12·T7.9): `usableGroups`(direct 만, 구독 order 순→키→무료)·`autoTarget`·`defaultPick(ov, last)`(마지막 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice` / 연결·상태 글자 키 단일 원천(순수, 글자 키 규칙이 바뀔 때): `connName`·`shortName`·`subStateKey`·`statusKey`·`effortKey`·`modelLabel`(select 값 ID)·`modelShort`(choice.shorts, 없으면 ID) |
| ConnBadge.tsx · providerError.ts(+test) | 배지: `connBadge.state` 글자(`AI: <자동 대상>`·없음·확인 중) + 구독 3점(점은 aria-hidden, `<이름> <카드 상태>` 글자가 버튼 이름에) / providerError: conns·auto·connBadge 로 백엔드 select 와 같게(확인 중 통과·자동 대상 없음·direct false·표에 없는 id) |
| usage/ (usageStore·view·UsageStatus·UsageBar·UsagePopup·ProviderLogo·UsageSettings) | 사용량 공유 상태·표시 계산 / 상태줄 묶음·팝업·링크 줄·로고 / AI 절 `사용량` 묶음 |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답(새 칸 conns·auto·connBadge 만)을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로(connChoice·providerError). 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키·로그인 코드 원문은 입력 칸 state 에만(로그·오류·DOM 속성 금지), 키 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 카탈로그 키만(`L_AI_*`·`L_SUB_*`·`L_CONN_*`·`L_SETTINGS_*`·`L_GENERAL_*`·`L_ABOUT_*`·`I_UPDATE_*`), 연결·상태·강도 키 조립은 connText 에서만. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell` — T2.6 대체·T2.8·T2.9·T12.4·T12.12·T5.11·T7.9(ConnPopover, 모델 짧은 이름)·T12.13(SubCard·배지·CLI 로그인 실패 카드)·T12.15·T12.16·T12.11·T12.24·T1.11·T13.x · connText 키 규칙 · 고정값 `ipc/overview.testkit`(`makeOverview`·`subConn`·`subConns`)
