# app/src/features/settings — AI 제공자 설정 화면 (F2) · 제공자·모델 고르기 부품 · AI 사용량 (F13) · 일반 항목
역할: AI 제공자 설정 모달(상태·우선순위·API 키·모델·추론 강도·사용량 묶음)·상태줄 배지(ConnBadge)·상태줄 사용량 묶음·생성·편집기가 쓰는 제공자·모델 고르기 부품·연결 고르기 순수 규칙·일반 항목(테마·대화 글자 크기) 상태. 제공자 표시·안내·사용량 표시·일반 항목 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2·F4·F7·F12·F13 · docs/design/ui.md · docs/design/connect.md(`settings_get`·`settings_usage` 행, V-10 테마) · docs/nav-drafts/f2-ai-structure.md §6 · docs/nav-drafts/s55-structure.md F3~F10 · 목업 prototype/index.html #settings #connBadge, prototype/usage-bar.html·settings-general.html(참고만)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `UsageStatus` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)` · `refreshUsageOf(id)`(생성·수정 성공 뒤 그 연결 1회 조회) · `useGeneral`·`setGeneral`(일반 항목, shell 이 테마 적용에 씀) · connChoice 는 아직 index 에 없음(F7b 에서 내보냄)

의존
- 들어오는 것: shell(AppFrame 배지·사용량 묶음·모달·일반 항목)·generate(index)·editor(index)
- 나가는 것: ipc(`settings` 묶음 — `usage`·`setUsage`·`setGeneral`·`UsageRow.hidden`), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore·generalStore import(순환 — 둘이 aiStore 를 구독)

| 파일 | 역할 |
|---|---|
| aiStore.ts · keyInput.ts | 공유 상태 + `useAiOverview()`. load·recheck·move·saveKey·removeKey·unlockKeys·setModel, 낙관 갱신 → 응답 교체, 실패면 원복 / `validateKey`(1~512 코드 포인트). `order` 타입 좁히기(SubId)는 F5 |
| generalStore.ts | 일반 항목 값: 저장 성공 값 우선, 없으면 aiStore 가 받은 `settings_get` 응답의 `general`(따로 부르지 않음 — StrictMode 1회 테스트), 받기 전 null. `setGeneral` 실패면 값 유지·오류는 부른 쪽으로. 연타 막기·저장 중 표시는 F4 화면 |
| connChoice.ts | 연결 고르기 순수 규칙(T12.12·T7.9 화면 몫): `usableGroups`(direct 인 연결만, 구독(order 순)→키→무료, 빈 묶음 뺌)·`autoTarget`·`defaultPick(ov, lastProvider)`(마지막 연결 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice`(자동이면 null). 확인 중(connBadge checking)엔 auto 가 없어 E_NO_PROVIDER — 화면(F7b)이 확인 중 표시 후 개요 갱신 때 다시 계산 |
| SettingsDialog.tsx · Settings.module.css · ProviderRow.tsx | 모달(표·안내·사용량 묶음·닫기/Esc, 포커스 가두기) / 행·`ModelRow`·펼침 칸. 옛 행 키는 `KEY_CONN` 으로 저장·삭제(F6 에서 지움) |
| ConnBadge.tsx · ProviderField.tsx · ModelEffortField.tsx · Fields.module.css · providerError.ts | 배지(`statusKey` 한 곳) / 제공자·모델·강도 select(칸 CSS 는 generate 와 두 벌) / E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정(옛 rows 칸 — connChoice 로 옮김 예정) |
| usage/usageStore.ts · usage/view.ts | 사용량 공유 상태(대상 `sync`, 켤 때·15분·창 복귀 자동 조회, 미룸 10초 재질문, `setUsage` 실패 되돌림) / 표시 계산 순수 함수(높은 쪽·남은 %·순서·접기·시간·오류 문구) |
| usage/UsageStatus·UsageBar·UsagePopup·ProviderLogo.tsx · Usage.module.css · UsageSettings.tsx(+css) | 상태줄 묶음(칩·`+n`·새로고침)·팝업·링크 줄·로고 / 설정 `사용량` 묶음(조회 켬/끔·숫자·표시·연결별 표시, 저장 중 막음·E_SAVE) |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 쓸 수 있는지는 `ConnRow.direct` 하나로(백엔드와 같은 판정). 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키 원문은 입력 칸 state 에만, 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 화면 흐름을 기다리게 하지 않는다. 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 `L_AI_*` 카탈로그 키만. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell`(배지·상태줄·테마) · ProviderField 는 generate/provider.test.tsx — T2.x(화면)·T12.12(connChoice)·T13.1·T13.6·T13.9·T13.12·T13.14 · 고정값은 `ipc/overview.testkit` 의 `makeOverview`
