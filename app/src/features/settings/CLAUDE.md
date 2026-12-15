# app/src/features/settings — AI 제공자 설정 화면 (F2) · 제공자·모델 고르기 부품 · AI 사용량 (F13)
역할: AI 제공자 설정 모달(상태·우선순위·API 키·모델·추론 강도·사용량 묶음)·상태줄 배지(ConnBadge)·상태줄 사용량 묶음·생성·편집기가 쓰는 제공자·모델 고르기 부품. 제공자 표시·안내·사용량 표시 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2·F4·F7·F12·F13 · docs/design/ui.md · docs/design/connect.md(`settings_usage` 행) · docs/nav-drafts/f2-ai-structure.md §6 · 목업 prototype/index.html #settings #connBadge, prototype/usage-bar.html(참고만)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `UsageStatus` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)` · `refreshUsageOf(id)`(생성·수정 성공 뒤 그 연결 1회 조회)

의존
- 들어오는 것: shell(AppFrame 배지·사용량 묶음·모달)·generate(index)·editor(index)
- 나가는 것: ipc(`settings` 묶음 — `usage`·`setUsage`·`UsageRow.hidden`), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`, aiStore → usageStore import(순환 — usageStore 가 aiStore 를 구독)

| 파일 | 역할 |
|---|---|
| aiStore.ts · keyInput.ts | 공유 상태 + `useAiOverview()`. load·recheck·move·saveKey·removeKey·unlockKeys·setModel, 낙관 갱신 → 응답 교체, 실패면 원복 / `validateKey`(1~512 코드 포인트) |
| SettingsDialog.tsx · Settings.module.css · ProviderRow.tsx | 모달(표·안내·사용량 묶음·닫기/Esc, 포커스 가두기) / 행·`ModelRow`·펼침 칸. 옛 행 키는 `KEY_CONN` 으로 저장·삭제(F6 에서 지움) |
| ConnBadge.tsx · ProviderField.tsx · ModelEffortField.tsx · Fields.module.css · providerError.ts | 배지(`statusKey` 한 곳) / 제공자·모델·강도 select(칸 CSS 는 generate 와 두 벌) / E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정 |
| usage/usageStore.ts | 사용량 공유 상태: 대상 계산 `sync`(연결됨·표시 켬·조회 켬·숨김 응답 제외, 새 대상·키링 잠금 참→거짓이면 그 연결 1회), 켤 때·15분·창 복귀 자동 조회, 미룸 10초 재질문, `setUsage` 저장 실패 되돌림 |
| usage/view.ts | 상태줄·팝업 표시 계산(높은 쪽·남은 %·순서·접기·시간 표기·오류 문구 매핑) — 순수 함수 |
| usage/UsageStatus·UsageBar·UsagePopup·ProviderLogo.tsx · Usage.module.css | 상태줄 묶음(칩·`+n`·새로고침)·위로 열리는 팝업·링크 줄·로고(머리글자) |
| usage/UsageSettings.tsx · UsageSettings.module.css | 설정 `사용량` 묶음: 구독 조회 켬/끔·숫자·표시·연결별 상태줄 표시 4개, 저장 중 막음·E_SAVE |

규칙
- 상태·배지·모델 목록·사용량 값은 백엔드 응답을 표시만 한다. 사용률로 자동 선택·실행 가능 여부를 바꾸지 않는다
- 키 원문은 입력 칸 state 에만, 표시는 `keyLast4` 만. 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다
- 사용량 조회는 연결마다 따로, 화면 흐름을 기다리게 하지 않는다. 실패해도 알림창 없이 그 연결 표시만 바뀐다
- 문구는 `L_AI_*` 카탈로그 키만. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell`(배지·상태줄) · ProviderField 는 generate/provider.test.tsx — T2.x(화면)·T13.1·T13.6·T13.9·T13.12·T13.14
