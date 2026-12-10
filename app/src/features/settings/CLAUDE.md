# app/src/features/settings — AI 제공자 설정 화면 (F2) · 제공자·모델 고르기 부품
역할: AI 제공자 설정 모달(3행 상태·우선순위·API 키·모델·추론 강도)·상태줄 배지(ConnBadge)·생성·편집기가 쓰는 제공자·모델 고르기 부품. 제공자 표시·안내 문구가 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2·F4·F7·F12 · docs/design/ui.md · docs/nav-drafts/f2-ai-structure.md §6 · docs/nav-drafts/s5-review.md V-7 · 목업 prototype/index.html #settings #connBadge(참고만)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey` · `ProviderField`(`allowAuto`)·`ModelEffortField`·`providerError(ov, provider, auto)`(generate·editor 가 씀)

의존
- 들어오는 것: shell(AppFrame 배지·모달)·generate(index)·editor(index)
- 나가는 것: ipc(`settings` 묶음), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·generate·editor import(순환), `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| aiStore.ts | 모듈 공유 상태 + `useAiOverview()`(useSyncExternalStore). load 1회·recheck·move·saveKey·removeKey·unlockKeys·setModel·clearError, 낙관 갱신 → 응답으로 교체, 실패면 원복 + error |
| keyInput.ts | `validateKey` — 코드 포인트 1~512, 공백·제어 문자 불가 |
| SettingsDialog.tsx · Settings.module.css | 모달(소개 두 줄·표·안내·다시 확인·닫기/Esc, 포커스 가두기) |
| ProviderRow.tsx | 행(우선순위·상태·API 키 칸)·`ModelRow`(모델 ID 그대로·강도, efforts 비면 끔)·펼침 칸(설치/로그인 안내·키 입력·삭제 확인). 옛 행 키는 `KEY_CONN`(claude→anthropic·codex→openai)으로 저장·삭제 — F6 에서 이 파일과 함께 지움(F12 과도기 결정) |
| ConnBadge.tsx · ConnBadge.module.css | 상태줄 배지 `AI: <기본 제공자>` + 점·상태 글자(`statusKey` 한 곳). 테스트는 shell/AppFrame.test.tsx |
| ProviderField.tsx · ModelEffortField.tsx · Fields.module.css | 제공자 select(사용 불가는 "이름 (상태)" 비활성, 자동 항목 선택) / 모델·강도 select(첫 확인 전 "확인 중", efforts 비면 "지원 안 함"). 칸 CSS 는 generate 와 같은 값 두 벌 — 바꿀 때 함께 |
| providerError.ts · providerError.test.ts | 확인 끝난 뒤 E_NO_PROVIDER·E_PROVIDER_UNUSABLE 판정. `auto` 면 null = 자동(기본 제공자 없을 때만 오류), 아니면 null = 고른 제공자 없음 |
| settings.logic.test.ts · SettingsDialog.test.tsx | 상태·검증·모달 렌더 테스트(ipc 모의) |

규칙
- 상태·점 색·배지·기본 제공자·모델·강도 목록은 백엔드 `AiOverview` 를 표시만 한다
- 키 원문은 입력 칸 state 에만. 상태·error·로그·props 에 남기지 않고 saveKey 가 true 일 때만 칸을 비운다. 표시는 `keyLast4` 만
- 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다(T2.8). busy 동안 바꾸는 칸 비활성
- 문구는 `L_AI_*` 카탈로그 키만. 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만

테스트: `npm test -- features/settings` · `npm test -- shell`(배지) · ProviderField 는 generate/provider.test.tsx — T2.1·T2.5·T2.8·T2.9(화면)
