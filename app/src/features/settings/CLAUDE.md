# app/src/features/settings — 큰 설정 창(AI·일반·정보) · 제공자·모델 고르기 부품 · AI 사용량 (F13)
역할: 설정 창(왼쪽 절 목록 AI·일반·정보, 스킬 절은 단계 5.6)·AI 절(구독·API 키·OpenRouter 카드·사용량 묶음)·일반 절(테마·대화 글자 크기·맞춤법)·정보 절(버전·자동 업데이트 확인·`지금 확인`·오픈 소스)·상태줄 배지(ConnBadge)·상태줄 사용량 묶음·생성·편집기가 쓰는 고르기 부품·연결 고르기 순수 규칙. 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2(키 규칙, 화면 줄은 F12 가 대체)·F4·F7·F12(234줄 설정 창, 238줄~ 카드 표, 269줄 화면 세부)·F13 · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md F3~F10 · 목업 prototype/settings-general.html·settings-ai.html·usage-bar.html(참고만)
공개 진입점(`index.ts` 만): `SettingsWindow`(`section?: "ai"|"general"|"about"` 기본 ai, `onUpdateFound` 필수 — 정보 절 새 버전을 shell 알림줄로) · `ConnBadge` · `UsageStatus` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)` · `refreshUsageOf(id)` · `useGeneral`·`setGeneral`(shell 테마 적용) · connChoice 는 F7b 에서 내보냄

의존
- 들어오는 것: shell(AppFrame 배지·사용량 묶음·설정 창·일반 항목·시작 업데이트 확인의 autoUpdate)·generate(index)·editor(index)
- 나가는 것: ipc(`settings`·`app.version`·`update.check`), ui(메시지·Modal·Icon)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore·loginStore import(순환 — 셋이 aiStore 를 씀)

| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·Esc·포커스 가두기·연 요소로 복귀, `role=dialog`)·왼쪽 `nav` 절 목록(`aria-current`)·절 본문. 열 때마다 시작 절부터. 절 목록 아이콘 없음 |
| AiSection.tsx(+test) · Settings.module.css | AI 절: 소개 + 맨 위 줄 `다시 확인` → `구독으로 연결`(SubCard 3장, order 순) → `API 키`(KeyCard 3장 + 저장 안내) → `무료로 써 보기 (OpenRouter)`(FreeCard) → 사용량 묶음. 묶음은 `Group` 하나로, 카드에 `locked = keyLocked`·`listFailed = modelsFailed.includes(id)`. Settings.module.css 는 ConnBadge·UsageSettings 도 씀(.dot·.green·.red·.gray·.err·.sub) |
| SubCard.tsx(+module.css·test) | 구독 카드(T12.13 상태 9종, 점 색은 백엔드 lamp·이 카드 로그인 중만 파랑): 순서·로그인·`로그인 취소`(starting 동안 막음)·주소 `열기`·`복사`·코드 칸+`코드 보내기`(원문은 입력 state 에만)·다른 계정·로그아웃(Modal 확인창, Esc 는 확인창만)·쓰지 않음. `direct` 이고 로그인 중이 아니면 카드 안 `CliPick`(T2.9: 모델 `CLI 기본값`=null + 카탈로그만, 강도 없으면 `지원 안 함` 비활성, 바로 저장·실패 되돌림). 로그인 중엔 다른 카드 막음. 실패는 카드 안(`params.card` 우선). agy 는 터미널 안내만. `cardText` export. SubCard.module.css 는 세 카드 공용 |
| KeyCard.tsx(+test) · FreeCard.tsx | API 키 카드(키 없음/`••••끝4`/잠김, 비제어 password 입력 — 원문은 DOM value 속성에도 안 씀, 저장 성공이면 폼 닫힘, 삭제는 자리 확인, `잠금 풀기`) · OpenRouter 카드(연결 = 로그인 PKCE·취소·연결 해제, 끝 4자리 안 보임, 자기 키 잠기면 `잠금 풀기`). 공용 `ModelPick`(HTTP: null 이면 첫 모델, 바로 저장·실패 되돌림)·`takeError`·`connName`·`actName`. keyLocked 면 모든 키·OpenRouter 조작 막음(T12.16). 모델 칸 세 벌(ModelPick·CliPick·ModelEffortField)은 F8~F10 에서 합칠 후보 |
| loginStore.ts(+test) | 앱 전체 로그인 하나: `start(conn, switchAccount)`·`cancel`·`submitCode`·`useLogin()`. 끝 이벤트 4종(finished 는 실린 개요로, 나머지는 settings.get)·회차 번호로 늦은 이벤트 무시. 10분 제한은 백엔드 timedOut |
| GeneralSection.tsx · AboutSection.tsx · Sections.module.css · sections.test.tsx | 일반 절(라디오 그룹 테마·글자 크기, 스위치 맞춤법) · 정보 절(`app.version`, 자동 확인 스위치, `지금 확인`, 오픈 소스). 공용 `useGeneralSave`(바로 저장·저장 중 절 전체 막음·E_SAVE 되돌림)·`Switch` |
| aiStore.ts · keyInput.ts · generalStore.ts | AI 공유 상태 + `useAiOverview()`: move(SubId)·setEnabled·setModel(rows·conns 낙관)·logout·saveKey·removeKey·unlockKeys·replaceOverview·reload(실패 원복) / `validateKey` / 일반 항목 값(저장 성공 값 우선, 없으면 `settings_get` 응답 general) |
| connChoice.ts | 연결 고르기 순수 규칙(T12.12·T7.9): `usableGroups`·`autoTarget`·`defaultPick(ov, last)`(마지막 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice`. 확인 중엔 E_NO_PROVIDER — F7b 가 확인 중 표시 후 다시 계산 |
| ConnBadge.tsx · ProviderField.tsx · ModelEffortField.tsx · Fields.module.css · providerError.ts | 배지(`statusKey` 한 곳) / 생성·편집용 제공자·모델·강도 select / E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정 — 옛 `rows` 칸을 씀(F7b~F10 에서 connChoice·카드 기준으로) |
| usage/usageStore.ts · usage/view.ts · usage/UsageStatus·UsageBar·UsagePopup·ProviderLogo.tsx · Usage.module.css · UsageSettings.tsx(+css) | 사용량 공유 상태·표시 계산 순수 함수 / 상태줄 묶음·팝업·링크 줄·로고 / AI 절 `사용량` 묶음. `Switch`·선택 묶음이 일반 절과 두 벌 |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로. 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키·로그인 코드 원문은 입력 칸 state 에만(로그·오류·DOM 속성 금지), 키 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 화면 흐름을 기다리게 하지 않는다. 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 카탈로그 키만(`L_AI_*`·`L_SUB_*`·`L_SETTINGS_*`·`L_GENERAL_*`·`L_ABOUT_*`·`I_UPDATE_*`). 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell` · ProviderField 는 generate/provider.test.tsx — T2.x·T2.6 대체·T2.8·T2.9(KeyCard·SubCard)·T12.4·T12.13·T12.15(SubCard·loginStore)·T12.16(KeyCard·AiSection)·T12.11·T12.12·T12.24·T1.11·T13.x · 고정값 `ipc/overview.testkit` 의 `makeOverview`
