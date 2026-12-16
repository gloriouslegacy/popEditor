# app/src/features/settings/chip — 연결 칩·팝업·연결 고르기 규칙
역할: 생성·편집기가 쓰는 연결 칩(ConnChip)·팝업(ConnPopover)과 그 순수 규칙(connChoice·providerError). 생성·편집기 연결 고르기 규칙이나 칩 모양이 바뀔 때 수정된다. 설정 카드·배지는 상위 폴더
설계: docs/spec/popeditor.md F2(65행 팝업 열 때 모델 목록 새로 고침 2026-12-16 사용자 확정, 66행 codex 도 대상 2026-12-17)·F5(113줄 자동 전환 없음)·F7·F12(235줄 칩·팝업, 2026-12-10 사용자 확정, 팝업 닫힘 2026-12-15 사용자 확정) · docs/design/ui.md 연결 칩 절 · docs/nav-drafts/s55-review.md S-7(2026-12-15 사용자 확정 — 5.6 전 분리) · 목업 prototype/connect-flows.html(참고만)

공개 진입점: 없음 — 밖은 상위 `features/settings/index.ts` 재수출만 씀(`ConnChip`·`ConnPopover`·`ConnValue`·`usableGroups`·`autoTarget`·`defaultPick`·`requestChoice`·`ConnGroup`·`ConnPick`·`providerError`)

의존
- 들어오는 것: 상위 settings index 재수출 — generate·editor 는 index 경유만
- 나가는 것: ipc(타입), ui(메시지), 상위 `../connText`(글자 키)·`../aiStore`(useAiOverview·refreshModels)
- 금지: 상위 카드 파일(SubCard·KeyCard·FreeCard·ModelPick·cardKit) import, `@tauri-apps/*` 직접, generate·editor import

| 파일 | 역할 |
|---|---|
| ConnChip.tsx · ConnPopover.tsx(+test) · Chip.module.css | 칩 `<짧은 이름|자동> · <모델 짧은 이름>`(확인 중이면 `확인 중…` 꺼짐, 없으면 E_NO_PROVIDER)·`fitValue`(null 일 때만 defaultPick, 직접 고른 연결은 못 쓰게 돼도 유지, 모델·강도만 목록에서 사라지면 null)·`popoverFill`(부른 쪽 상자 폭, 기본은 칩 왼쪽 320px)·팝업을 열 때 `refreshModels()`(aiStore 가 대상·간격을 정함) · 팝업(자동 줄 → 묶음별 기본 모델·모델 줄 `짧은 이름 + 회색 ID .modelId`(같으면 생략, agy·codex 표시 이름도 같음) → 강도 버튼 → `모델 관리…` 콜백 → 안내 3종, ↑↓ 는 목록 줄만). 닫힘: 자동·모델 줄을 고르면 `choose`(값 반영 후 닫음), 강도 버튼은 열린 채, Esc·바깥 클릭 — 모두 칩으로 포커스. 시험은 상위 index 경유 |
| connChoice.ts(+test) | 순수 규칙(T12.12·T7.9): `usableGroups`(direct 만, 구독 order 순→키→무료)·`autoTarget`·`defaultPick(ov, last)`(마지막 → `"auto"` → `"E_NO_PROVIDER"`)·`requestChoice` |
| providerError.ts(+test) | conns·auto·connBadge 로 백엔드 select 와 같게(확인 중 통과·자동 대상 없음 E_NO_PROVIDER·direct false E_PROVIDER_UNUSABLE·표에 없는 id) |

규칙
- 쓸 수 있는지는 `ConnRow.direct` 하나로. 고른 값은 이번 요청에만(설정 저장 없음). 문구·키 조립은 connText 만
- 다른 feature 부품의 내부 DOM 에 기대는 CSS 금지 — 모양은 prop(`popoverFill`)으로

테스트: `npm test -- features/settings/chip` — T5.11·T7.9·T12.12·모델 짧은 이름·팝업 닫힘·팝업 열 때 목록 새로 고침(claude 0회·codex 포함, ConnPopover) · connChoice · providerError · 팝업이 고른 뒤 닫히므로 generate·editor 칩 시험은 다시 열어 확인
