# app/src/features/settings — 큰 설정 창(AI·일반·정보) · 제공자·모델 고르기 부품 · AI 사용량 (F13)
역할: 설정 창(왼쪽 절 목록 AI·일반·정보, 스킬 절은 단계 5.6)·AI 절(구독 카드·키·모델·사용량 묶음)·일반 절(테마·대화 글자 크기·맞춤법)·정보 절(버전·자동 업데이트 확인·`지금 확인`·오픈 소스)·상태줄 배지(ConnBadge)·상태줄 사용량 묶음·생성·편집기가 쓰는 고르기 부품·연결 고르기 순수 규칙. 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2·F4·F7·F12(234줄 설정 창, 238줄~ 구독 카드 표, 269줄 화면 세부)·F13 · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md F3~F10 · 목업 prototype/settings-general.html·settings-ai.html·usage-bar.html(참고만)
공개 진입점(`index.ts` 만): `SettingsWindow`(`section?: "ai"|"general"|"about"` 기본 ai, `onUpdateFound` 필수 — 정보 절 새 버전을 shell 알림줄로) · `ConnBadge` · `UsageStatus` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)` · `refreshUsageOf(id)` · `useGeneral`·`setGeneral`(shell 테마 적용) · connChoice 는 F7b 에서 내보냄

의존
- 들어오는 것: shell(AppFrame 배지·사용량 묶음·설정 창·일반 항목·시작 업데이트 확인의 autoUpdate)·generate(index)·editor(index)
- 나가는 것: ipc(`settings`·`app.version`·`update.check`), ui(메시지·Modal·Icon)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore·loginStore import(순환 — 셋이 aiStore 를 씀)

| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·Esc·포커스 가두기·연 요소로 복귀, `role=dialog`)·왼쪽 `nav` 절 목록(`aria-current`)·절 본문. 열 때마다 시작 절부터. 절 목록 아이콘 없음 |
| AiSection.tsx(+test) · Settings.module.css · ProviderRow.tsx | AI 절: 맨 위 줄 오른쪽 `다시 확인` → 구독 카드 3장(order 순) → 옛 표(키·모델·무료 — F6 에서 카드로 바꾸며 표·ProviderRow 삭제, 그때까지 순서·상태가 두 번 보임) → 사용량 묶음 |
| SubCard.tsx(+module.css·test) | 구독 카드(T12.13 상태 9종 글자·점 색은 백엔드 lamp, 이 카드 로그인 중만 파랑): 순서 위·아래·로그인·`로그인 취소`(starting 동안 막음)·`브라우저가 열리지 않았나요?`+주소 `열기`·`복사`·코드 칸+`코드 보내기`(원문은 입력 state 에만)·다른 계정·로그아웃(ui/Modal 확인창, Esc 는 확인창만)·쓰지 않음. 로그인 중엔 다른 카드 로그인·로그아웃 막음. 실패는 카드 안(`params.card` 문구 우선). agy 는 터미널 안내만. `연결됨 · <종류>` 는 ConnRow 에 종류 칸이 없어 보류 |
| loginStore.ts(+test) | 앱 전체 로그인 하나: `start(conn, switchAccount)`·`cancel`·`submitCode`·`useLogin()`(conn·step starting/started/url·url·codeInput·sending·failed). 끝 이벤트 4종(finished 는 실린 개요로, 나머지는 settings.get)·회차 번호로 늦은 이벤트 무시. 10분 제한은 백엔드 timedOut |
| GeneralSection.tsx · AboutSection.tsx · Sections.module.css · sections.test.tsx | 일반 절(라디오 그룹 테마·글자 크기, 스위치 맞춤법) · 정보 절(`app.version`, 자동 확인 스위치, `지금 확인`, 오픈 소스 `openLink("source")`). 공용 `useGeneralSave`(바로 저장·저장 중 절 전체 막음·E_SAVE 되돌림)·`Switch` |
| aiStore.ts · keyInput.ts · generalStore.ts | AI 공유 상태 + `useAiOverview()`: move·setEnabled(낙관)·logout·saveKey·removeKey·unlockKeys·setModel·replaceOverview·reload(실패 원복, `move` SubId 좁히기는 F6) / `validateKey` / 일반 항목 값(저장 성공 값 우선, 없으면 `settings_get` 응답 general) |
| connChoice.ts | 연결 고르기 순수 규칙(T12.12·T7.9): `usableGroups`(direct 만, 구독 order 순→키→무료)·`autoTarget`·`defaultPick(ov, last)`(마지막 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice`. 확인 중엔 E_NO_PROVIDER — F7b 가 확인 중 표시 후 다시 계산 |
| ConnBadge.tsx · ProviderField.tsx · ModelEffortField.tsx · Fields.module.css · providerError.ts | 배지(`statusKey` 한 곳) / 제공자·모델·강도 select / E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정(옛 rows — connChoice 로 옮김 예정) |
| usage/usageStore.ts · usage/view.ts · usage/UsageStatus·UsageBar·UsagePopup·ProviderLogo.tsx · Usage.module.css · UsageSettings.tsx(+css) | 사용량 공유 상태(대상 `sync`, 자동 조회, 미룸 재질문, `setUsage` 되돌림)·표시 계산 순수 함수 / 상태줄 묶음·팝업·링크 줄·로고 / AI 절 `사용량` 묶음. `Switch`·선택 묶음이 일반 절과 두 벌 |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로. 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키·로그인 코드 원문은 입력 칸 state 에만, 키 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 화면 흐름을 기다리게 하지 않는다. 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 카탈로그 키만(`L_AI_*`·`L_SUB_*`·`L_SETTINGS_*`·`L_GENERAL_*`·`L_ABOUT_*`·`I_UPDATE_*`). 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell`(배지·상태줄·테마·설정 창 열기) · ProviderField 는 generate/provider.test.tsx — T2.x(AiSection·SettingsWindow)·T12.4·T12.13·T12.15(SubCard·loginStore)·T12.11·T12.12·T12.24·T1.11·T13.x · 고정값 `ipc/overview.testkit` 의 `makeOverview`
