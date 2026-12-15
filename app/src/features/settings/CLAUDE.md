# app/src/features/settings — 큰 설정 창(AI·일반·정보) · 제공자·모델 고르기 부품 · AI 사용량 (F13)
역할: 설정 창(왼쪽 절 목록 AI·일반·정보, 스킬 절은 단계 5.6)·AI 절(상태·우선순위·API 키·모델·추론 강도·사용량 묶음)·일반 절(테마·대화 글자 크기·맞춤법)·정보 절(버전·자동 업데이트 확인·`지금 확인`·오픈 소스)·상태줄 배지(ConnBadge)·상태줄 사용량 묶음·생성·편집기가 쓰는 고르기 부품·연결 고르기 순수 규칙. 설정 항목·제공자 표시·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F1(정보 절 `지금 확인`)·F2·F4·F7·F12(234줄 설정 창)·F13 · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10) · docs/nav-drafts/s55-structure.md F3~F10 · 목업 prototype/settings-general.html·settings-ai.html·usage-bar.html(참고만)
공개 진입점(`index.ts` 만): `SettingsWindow`(`section?: "ai"|"general"|"about"` 기본 ai, `onUpdateFound` 필수 — 정보 절 새 버전을 shell 알림줄로) · `ConnBadge` · `UsageStatus` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)` · `refreshUsageOf(id)` · `useGeneral`·`setGeneral`(shell 테마 적용) · connChoice 는 F7b 에서 내보냄

의존
- 들어오는 것: shell(AppFrame 배지·사용량 묶음·설정 창·일반 항목·시작 업데이트 확인의 autoUpdate)·generate(index)·editor(index)
- 나가는 것: ipc(`settings`·`app.version`·`update.check`), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore import(순환 — 둘이 aiStore 를 구독)

| 파일 | 역할 |
|---|---|
| SettingsWindow.tsx(+module.css·test) | 창 틀(제목·닫기·Esc·포커스 가두기·연 요소로 복귀, `role=dialog`)·왼쪽 `nav` 절 목록(`aria-current`)·절 본문. 열 때마다 시작 절부터. 절 목록 아이콘 없음(ui/Icon 에 없음) |
| AiSection.tsx(+test) · Settings.module.css · ProviderRow.tsx | AI 절 본문(옛 모달 내용: 표·안내·사용량 묶음·`다시 확인` 은 절 아래 — 카드·제목줄 배치는 F5) / 행·`ModelRow`·펼침 칸. 옛 행 키는 `KEY_CONN`(F6 에서 지움) |
| GeneralSection.tsx · AboutSection.tsx · Sections.module.css · sections.test.tsx | 일반 절(라디오 그룹 테마·글자 크기, 스위치 맞춤법) · 정보 절(`app.version`, 자동 확인 스위치, `지금 확인` → 최신 문구/`onUpdateFound`/실패 문구, 오픈 소스 `openLink("source")`). 공용 `useGeneralSave`(바로 저장·저장 중 절 전체 막음·E_SAVE 되돌림)·`Switch`. general 받기 전엔 빈 본문 |
| aiStore.ts · keyInput.ts · generalStore.ts | AI 공유 상태 + `useAiOverview()`(낙관 갱신 → 응답 교체, 실패 원복, `order` SubId 좁히기는 F5) / `validateKey` / 일반 항목 값(저장 성공 값 우선, 없으면 aiStore 의 `settings_get` 응답 general, 실패면 값 유지·오류는 부른 쪽) |
| connChoice.ts | 연결 고르기 순수 규칙(T12.12·T7.9): `usableGroups`(direct 만, 구독 order 순→키→무료)·`autoTarget`·`defaultPick(ov, last)`(마지막 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice`. 확인 중엔 E_NO_PROVIDER — F7b 가 확인 중 표시 후 다시 계산 |
| ConnBadge.tsx · ProviderField.tsx · ModelEffortField.tsx · Fields.module.css · providerError.ts | 배지(`statusKey` 한 곳) / 제공자·모델·강도 select / E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정(옛 rows — connChoice 로 옮김 예정) |
| usage/usageStore.ts · usage/view.ts | 사용량 공유 상태(대상 `sync`, 자동 조회, 미룸 재질문, `setUsage` 되돌림) / 표시 계산 순수 함수 |
| usage/UsageStatus·UsageBar·UsagePopup·ProviderLogo.tsx · Usage.module.css · UsageSettings.tsx(+css) | 상태줄 묶음·팝업·링크 줄·로고 / AI 절 `사용량` 묶음(저장 중 막음·E_SAVE). `Switch`·선택 묶음이 일반 절과 두 벌 |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로. 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키 원문은 입력 칸 state 에만, 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 화면 흐름을 기다리게 하지 않는다. 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 카탈로그 키만(`L_AI_*`·`L_SETTINGS_*`·`L_GENERAL_*`·`L_ABOUT_*`·`I_UPDATE_*`). 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell`(배지·상태줄·테마·설정 창 열기) · ProviderField 는 generate/provider.test.tsx — T2.x(AiSection·SettingsWindow)·T12.11(절 이동)·T12.12·T12.24·T1.11(정보 절)·T13.x · 고정값 `ipc/overview.testkit` 의 `makeOverview`
