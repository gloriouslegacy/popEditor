# app/src/features/settings/skills — 설정 창 스킬 절 (F15)
역할: 설정 창 `스킬` 절(목록·찾기·켜기·삭제 확인·내보내기·새로 만들기·편집·복제 폼·`추가` 가져오기 4경로)과 스킬 목록 공유 상태·폼 사전 검사. 스킬 목록 표시·폼·가져오기 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F15 · docs/nav-drafts/s56-structure.md §1-2·§2·§4·§7(F2~F5) · docs/nav-drafts/s56-review.md §6(C1~C2c 정리) · docs/design/ui.md · 목업 prototype/settings-skills.html(참고만, import·복사 금지)
공개 진입점: 상위 `SettingsWindow` 가 `SkillsSection` 을 그린다. 다른 곳은 `skillsStore`(`useSkills`·`getSkillsState`·`load`·`refresh`)·`skillRules`(`shownTitle`·`shownDescription`)만 — skillPick 이 직접, generate·editor 는 settings index 의 skillPick 재수출로
의존
- 나가는 것: ipc(`skills` — 가져오기 `importFolder`·`importZip`·`importText`·`importLink`, 취소 null), ui(messages·`getLanguage`·Modal(`wide`)·Icon), domain(limits)
- 금지: `@tauri-apps/*` 직접, `window.alert`·`window.confirm`(dialog 플러그인이 바꿔 끼워 막힘 — 확인은 `ui/Modal`), skillPick·generate·editor import, 자체 Tab·Esc 가두기(창은 `ui/Modal`)
| 파일 | 역할 |
|---|---|
| skillsStore.ts(+test) | 목록 공유 상태: `load`(한 번)·`refresh`(실패면 지난 목록 + error)·`clearError`·`save`(사전 검사 걸리면 ipc 안 부르고 throw — 폼이 칸 옆에, busy 면 null)·`remove`·`setEnabled`(낙관 → 실패 되돌림, 실패는 state.error·boolean) |
| skillRules.ts(+test) | `checkSkill`(백엔드 rules.rs·commands_input 과 같은 판정·순서·코드·params — 이름 길이는 UTF-8 바이트, 글자 수는 코드 포인트, 함께 바꿈)·`filterSkills`(제목·이름·설명, 앞뒤 공백 빼고 대소문자 무시, 기본 스킬은 보이는 언어 글)·`copyName`(`-copy`·`-copy-2`…, 64자 넘으면 뒤를 자르고 끝 `-` 뺌) |
| SkillsSection.tsx · SkillRow.tsx · useSkillActions.ts · Skills.module.css(+SkillsSection.test) | 절: 소개 + `추가`·`새로 만들기`·찾기 칸·목록(불러오는 중·읽기 실패·목록 0·찾기 0)·`NoteBox` 하나(마지막 일만). 절 열 때 `clearError` → `refresh`. 삭제 확인은 Modal(Esc 는 확인창만). 행: 제목·이름·기본/내 표지·설명·쓰는 곳·쓰는 때·켜기 스위치(`role=switch`)·더 보기 메뉴(dots 아이콘, 내: 편집·복제·내보내기·삭제 / 기본: 복제·내보내기). 동작 묶음 `useSkillActions`(`begin` = 지난 안내·오류 지움, 내보내기 null 이면 아무것도 안 함, 삭제·이름 바꾸기 뒤 포커스는 찾기 칸). Skills.module.css 289줄 — 더할 것은 새 module.css(폼 규칙을 SkillForm.module.css 로) |
| useMenuButton.ts(+test) | `추가`·더 보기 메뉴 공용 훅(busy): ↑↓ 순환·Enter·Esc 는 메뉴만 닫고 단추로 포커스·Tab·바깥 누르기는 닫기만·busy 면 안 열림·고른 뒤 단추 포커스. 단추 아래 공간(`window.innerHeight` 기준)이 메뉴 높이보다 작으면 `.up` 으로 위로 열림 |
| SkillForm.tsx(+test) | 폼(`<Modal wide>`, 이름·제목·설명·본문·쓰는 때·쓰는 곳, 새로 만들기 기본 = 부를 때만·둘 다, 글자 수 표시·maxlength 없음 — 승인 목업대로): 편집·복제는 `skills.get` 본문으로, 복제 이름 `copyName`. 오류는 field 칸(`aria-invalid`·`describedby`·포커스, E_DUP_NAME 은 이름 칸) / 없으면 상자. saved → 닫고 `I_SKILL_SAVED` · exists → `SameName` 확인 → overwrite · E_SAVE → 입력 보존 + 목록 다시. 편집은 `original` |
| ImportMenu.tsx · importFlow.ts(+ImportMenu.test) | `추가` 메뉴(chevron-down 아이콘, `useMenuButton`) 폴더·zip(대화상자는 백엔드, null 이면 아무것도 안 함)·붙여넣기 창(`<Modal wide>`, 여러 줄, 2MB 는 ipc 가 invoke 전 E_FILE_SIZE)·링크 창(한 줄, trim). `useImportFlow(onBegin)`(+내부 `useOutcome`): 창 열기·시작 때 onBegin, exists → `SameName` → `importText(text, true)`, 안내 skipped·fixed 는 첫 응답 값. 진행 중 `running` ref + 추가·창 단추·Esc·행 조작 잠금("가져오는 중…"). 오류는 창이 열려 있으면 칸 아래(넣은 글 보존), 아니면 NoteBox |
| skillsUi.tsx | 공용 `SameName`(같은 이름 확인)·`NoteBox`(줄 배열, 안내 status + info 아이콘 / 오류 alert + warning 아이콘)·`errorText`(목록·삭제·켜기·내보내기 실패도 이것으로)·`LABEL`(field → `L_FIELD_*`, `entries`·`when` 포함) |
규칙
- 문구는 카탈로그 키만(`L_SKILL_*`·`I_SKILL_*`), 기본 스킬 제목·설명은 `titleKey`·`descriptionKey` 를 화면 언어로. 오류 field 는 `L_FIELD_*` 로 보임(F14). 가져온 글이 AI 지시가 된다는 안내는 명세에 없어 넣지 않음(메인 결정 2026-12-16)
- 남은 것: 위로 열기는 창 높이 기준이라 설정 창 본문 스크롤 상자 끝 행 메뉴가 잘릴 수 있음(실기에서 보이면 가까운 스크롤 조상 기준으로) · 첫 읽기 실패에 다시 읽기 없음 · busy 중 저장은 말없이 무시 · 가져오는 중 창을 닫으면 결과 표시만 버림
테스트: `npm test -- features/settings/skills` — T15.1~T15.3(화면 4경로·건너뜀 안내·같은 이름 재전송)·T15.4(새로 만들기·편집·복제 이름·찾기·삭제 확인)·T15.11(기본 4종 두 언어)·T15.13(폼 경계값)·T15.14(E_SAVE·고쳐 받음 안내)·메뉴 위/아래 열기
