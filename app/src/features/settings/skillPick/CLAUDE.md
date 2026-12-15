# app/src/features/settings/skillPick — 입력칸 스킬 칩 고르기 (F15)
역할: 생성·수정 입력칸에서 `/`·`$` 로 스킬 칩을 부르는 규칙·훅·팝업·칩 부품과, 두 입력칸이 함께 쓰는 배선(`useSkillField`·`SkillOverAlert`). 칩 부르기·후보·합계 판정·입력칸 배선이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F15(칩 — 입력칸 맨 앞) · docs/nav-drafts/s56-structure.md §4·§5·§7(F6a·F6b) · docs/nav-drafts/s56-review.md §4 D1·§6 C3 · 목업 prototype/skill-pick.html(참고만)
공개 진입점: 상위 `settings/index.ts` 재수출로만 — `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`(generate·editor 가 씀) · `useSkillTrigger`·`skillComboProps`(SkillPick.test 가 index 로 씀)
의존
- 나가는 것: 같은 settings 의 `skills/skillsStore`(`useSkills`·`load`)·`skills/skillRules`(`shownTitle`), ui(messages·Icon), domain(limits)
- 금지: `@tauri-apps/*` 직접, generate·editor import, skills 폴더 파일 고치기(규칙 원천은 그쪽)
| 파일 | 역할 |
|---|---|
| pick.ts(+test) | `selectSkills(rows, place, chips)` = 백엔드 `skills/select.rs` 와 같은 판정(스스로 쓰기 목록 순 → 칩 고른 순, 이름 같으면 한 번, 칩 찾기는 ASCII 대소문자 무시, 칩 오류 E_FORMAT{field `L_FIELD_SKILLS`, example `L_SKILL_CHIP_EXAMPLE`} 가 합계보다 먼저, 합계 UTF-8 `bodyBytes` > skillsRequestMaxBytes → E_SKILL_TOTAL{limit KiB}) — 공유 고정값 `app/shared/fixtures/skills/select.json` 15사례 통과(`_note` 무시) · `skillsOver`(보낼 수 없으면 오류, 목록을 못 읽었는데 칩이 있으면 E_FORMAT) · `candidates`(켜짐·쓰는 곳 맞음·아직 칩 아님, 제목·이름만 거름 — 설명 안 봄) |
| useSkillTrigger.ts(+test) | 커서 앞 글 전체가 `/검색어`·`$검색어` 일 때만 열림(맨 앞만 — 명세), 후보 0·Esc 면 닫고 글자 유지, ↑↓ 순환·Enter 고름(IME 조합 중 무시) → `onPick(이름, /검색어 뺀 글)`·커서 맨 앞. 마운트 때 `load()` 한 번 |
| useSkillField.ts(+test) · SkillOverAlert.tsx | `useSkillField(place, {chips, onChips, onText, inputRef})` → `{trigger, listId, comboProps, remove, error}`: 팝업 부르기·칩 더하기(검색어 뺀 글로)·빼기 뒤 입력칸 포커스·콤보박스 속성(blur 때 닫기)·`skillsOver` 판정을 한곳에서. 칩 상태·수명(결과면 비움·실패/취소면 남김)·blur 앞 일(생성 touched)은 호출부 / `SkillOverAlert{error, onOpen}`: 합계 초과 안내(`role=alert`, 글 아래 `설정 열기` 단추, 두 화면 같은 모양) |
| SkillPopup.tsx · SkillChips.tsx · Pick.module.css(+SkillPick.test) | 팝업: hits·active 를 listbox·option(id `<id>-<i>`)으로, 후보 0 이면 안 그림, mousedown 막아 입력칸 포커스 유지, `up` 이면 위로 열림(수정 화면) · `skillComboProps(trigger, id)`(role combobox·aria-controls 는 열렸을 때만·activedescendant) — id 는 입력칸마다 `useId` / 칩: book 아이콘 + 제목(목록에 없으면 이름) + `×`(`L_SKILL_CHIP_REMOVE{title}`), 칩 0 이면 안 그림. 그림자 `--shadow-pop` |
규칙
- 판정을 바꾸면 select.rs·select.json 과 함께(세 곳 같은 결과, 오류 field 도 같은 키). 화면 문구는 카탈로그 키만, CSS 값은 연결 칩(chip/Chip.module.css) 규칙을 따름. 새 입력칸이 칩을 쓰면 `useSkillField` 로(배선을 다시 쓰지 않음)
- 받아들인 것: 커서가 검색어 가운데면 커서 앞만 지움 · Shift/Ctrl+Enter 도 고름 · `×` 26px(2026-12-16 사용자 확정)
테스트: `npm test -- features/settings/skillPick` — T15.7(합계·고정값·초과 안내)·T15.8(후보·훅·팝업·칩·칩 고르기·× 뒤 포커스·blur 닫힘)·T14.5(칩 오류 field 가 ko·en 문구로)
