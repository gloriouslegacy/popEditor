# app/src/features/settings/skills — 설정 창 스킬 절 (F15)
역할: 설정 창 `스킬` 절(목록·찾기·켜기·삭제 확인·내보내기, 단계 5.6 F4 폼·F5 가져오기가 더해짐)과 스킬 목록 공유 상태·폼 사전 검사. 스킬 목록 표시·폼 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F15 · docs/nav-drafts/s56-structure.md §2·§4·§7(F2~F5) · docs/design/ui.md · 목업 prototype/settings-skills.html(참고만, import·복사 금지)
공개 진입점: 상위 `SettingsWindow` 가 `SkillsSection` 을 그린다. 다른 곳(skillPick·generate·editor)은 `skillsStore`(`useSkills`·`getSkillsState`·`load`·`refresh`)·`skillRules`(`shownTitle`·`shownDescription`)만 — index 재수출은 F6b
의존
- 나가는 것: ipc(`skills`·`getLanguage` 는 ui), ui(messages·Modal·Icon), domain(limits)
- 금지: `@tauri-apps/*` 직접, `window.alert`·`window.confirm`(dialog 플러그인이 바꿔 끼워 막힘 — 확인은 `ui/Modal`), skillPick·generate·editor import
| 파일 | 역할 |
|---|---|
| skillsStore.ts(+test) | 목록 공유 상태: `load`(한 번)·`refresh`(실패면 지난 목록 + error)·`clearError`·`save`(사전 검사 걸리면 ipc 안 부르고 throw — 폼이 칸 옆에)·`remove`·`setEnabled`(낙관 → 실패 되돌림, 실패는 state.error·boolean)·busy 중 또 부르면 무시 |
| skillRules.ts(+test) | `checkSkill`(백엔드 rules.rs·commands_input 과 같은 판정·순서·코드·params — 이름 길이는 UTF-8 바이트, 글자 수는 코드 포인트, 함께 바꿈)·`filterSkills`(제목·이름·설명, 앞뒤 공백 빼고 대소문자 무시, 기본 스킬은 보이는 언어 글)·`copyName`(`-copy`·`-copy-2`…, 64자 넘으면 뒤를 자르고 끝 `-` 뺌) |
| SkillsSection.tsx · SkillRow.tsx · Skills.module.css(+SkillsSection.test) | 절: 소개·찾기 칸·목록(불러오는 중·읽기 실패·목록 0·찾기 0)·`NoteBox`(안내 status / 오류 alert, 목업 `#note` 상자). 절 열 때 `clearError` → `refresh`. 행: 제목·이름·기본/내 표지·설명·쓰는 곳·쓰는 때·켜기 스위치(`role=switch`, 바꾸는 중 `aria-disabled`)·더 보기 메뉴(기본: 내보내기 / 내: 내보내기·삭제, ↑↓·Enter·Esc). 내보내기 `skills.export(name, getLanguage())` null 이면 아무것도 안 함. 삭제 뒤 포커스는 찾기 칸. SkillsSection 컴포넌트 77줄 — F4·F5 가 더하면 동작 묶음을 훅으로 뗀다 |
규칙
- 문구는 카탈로그 키만(`L_SKILL_*`·`I_SKILL_*`), 기본 스킬 제목·설명은 `titleKey`·`descriptionKey` 를 화면 언어로
- 남은 것: 점 세 개·info 아이콘이 `ui/Icon` 에 없음(SkillRow 인라인 SVG, 안내 상자 아이콘 없음) · 메뉴는 아래로만 열림 · 첫 읽기 실패에 다시 읽기 단추 없음
테스트: `npm test -- features/settings/skills` — T15.4(찾기·복제 이름·삭제 확인)·T15.11(기본 4종 두 언어)·T15.13(폼 경계값)
