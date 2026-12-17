# app/src/features/settings/chip — AI 고르기(연결·모델 메뉴)·연결 고르기 규칙
역할: 시안 생성·편집기 입력 카드 아래 `AiPick`(연결 메뉴 ConnMenu·모델·강도 메뉴 ModelMenu)과 그 순수 규칙(connChoice·providerError). 생성·편집기 연결 고르기 규칙이나 메뉴 모양이 바뀔 때 수정된다. 설정 카드·배지는 상위 폴더
설계: docs/spec/popeditor.md F2(65·66행 메뉴 열 때 모델 목록 새로 고침)·F5(113줄 자동 전환 없음)·F7·F12 · docs/spec/v020.md F18(모델별 강도)·F21(T21.9 메뉴)·F22(자동 없음·기본 AI, T22.1·T22.3·T22.4) · docs/design/ui.md `v0.2.0 화면 배치` AI 고르기 · docs/nav-drafts/s8-structure.md §11-1 · 목업 prototype/v2-editor-a.html·v2-generate.html(참고만)

공개 진입점: 없음 — 밖은 상위 `features/settings/index.ts` 재수출만 씀(`AiPick`·`ConnValue`·`requestChoice`·`providerError`)

의존
- 들어오는 것: 상위 settings index 재수출 — generate·editor 는 index 경유만. 상위 `DefaultAiPick` 은 connText 만 함께 씀
- 나가는 것: ipc(타입), ui(메시지·Icon·useMenuButton·Menu.module.css), 상위 `../connText`(글자 키)·`../modelRules`(effortsFor·fitEffort)·`../aiStore`(useAiOverview·refreshModels)
- 금지: 상위 카드 파일(SubCard·KeyCard·FreeCard·ModelPick·cardKit) import, `@tauri-apps/*` 직접, generate·editor import

| 파일 | 역할 |
|---|---|
| AiPick.tsx(+module.css·test) | `{value, onChange, place, lastProvider, onManage, disabled}`: 단추 둘(연결 짧은 이름 · 모델 짧은 이름+강도). 값은 `fitValue` 로 맞춤. 기본 AI 없음(NO_DEFAULT)이면 안내 + 설정 열기. 연결 메뉴를 열 때 `refreshModels()`(aiStore 가 대상·간격을 정함). 작업 중 `disabled` |
| ConnMenu.tsx(+test) | 연결 메뉴: `menuRows` 7종 모두(구독 → API 키 → 무료), 못 쓰는 줄은 aria-disabled + 상태 글자, 끝에 `모델 관리…`(onManage). 고르면 그 연결 설정값(모델·강도 null)으로 닫음 |
| ModelMenu.tsx(+test) | 모델 줄(`짧은 이름 + 회색 ID`, 같으면 생략) + 강도 줄(`effortsFor(choice, 모델)`, 비면 없음). 모델을 바꾸면 `fitEffort` 로 강도 맞춤(F18). 값은 이번 요청에만 |
| connChoice.ts(+test) | 순수 규칙: `defaultPick(ov, place, last)`(생성 = 기본 AI, 편집기 = 마지막 연결이 direct 면 그것 아니면 기본 AI, 없으면 `"NO_DEFAULT"`)·`shownModel`·`fitValue`(null 일 때만 defaultPick, 고른 연결은 못 쓰게 돼도 유지, 모델·강도만 목록에서 사라지면 null)·`menuRows`·`requestChoice` |
| providerError.ts(+test) | `providerError(ov, provider)` — 백엔드 select 와 같게: 확인 전·확인 중 통과, null·표에 없는 id → E_NO_PROVIDER, direct false → E_PROVIDER_UNUSABLE |

규칙
- 쓸 수 있는지는 `ConnRow.direct` 하나로. 자동 고르기 없음(F22) — 못 쓰는 연결을 다른 연결로 바꾸지 않는다. 고른 값은 이번 요청에만(설정 저장 없음). 문구·키 조립은 connText 만, 강도 규칙은 modelRules 만
- 메뉴 키보드는 ui `useMenuButton` 규칙(↑↓·Enter·Esc 는 단추로 포커스). 다른 feature 부품의 내부 DOM 에 기대는 CSS 금지

테스트: `npm test -- features/settings/chip` — AiPick(T22.1 처음 값·NO_DEFAULT 안내·열 때 목록 새로 고침 claude 0회)·ConnMenu(T21.9 7종·못 쓰는 줄)·ModelMenu(F18 모델별 강도·맞춘 강도)·connChoice·providerError(T22.3)
