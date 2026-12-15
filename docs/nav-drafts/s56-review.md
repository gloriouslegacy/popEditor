# 단계 5.6 끝 구조 점검 — 스킬 (F15) (초안, architect 2026-12-16)

> 범위: 커밋 `bd422ce..a3f9088`(구조안부터 F8 까지 22건, 코드 첫 커밋 `bc1bd32`) · `app/` 141파일 +12,573/−345 [실측 git diff --stat]
> 근거: 명세 F15·F14(T14.5) · `s56-structure.md`(§1~§10) · `s56-precheck.md` · `docs/structure.md` · baseline D3 · 모듈 안내(src-tauri·skills·jobs·ai·features/settings·settings/skills·skillPick·generate·editor·ui·shell·ipc) · 코드 실측(wc, `crate::`·import 간선 grep, 스크래치 스크립트: 인라인 시험 앞 줄 수·함수 길이 괄호 세기·`field` 값 수집·T 번호 → 시험 파일)
> 시험 실행: `cargo test --workspace` 1,262 통과·0 실패·20 무시(앱 lib 1,051) · `npm test` 76파일 1,766 통과 (2026-12-16 01:08~01:11) [실측]. 알려진 불안정 `ai::usage::claude::tests::deadline_and_cancel_leave_no_process` 는 이번 실행에서 실패하지 않았다.
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드·안내 파일은 고치지 않았다.

## 0. 결론 (메인이 읽을 칸)
- **판정: 조건부 진입 가능.** F15 시험(T15.1~T15.14)은 모두 대응 시험이 있고 통과했다 [실측]. D3 경계(skills ↔ jobs ↔ ai·settings, settings/skills ↔ skillPick ↔ generate/editor)는 구조안대로이고 역행 간선은 0이다 [실측]. 남은 것은 다음 단계(6, F9 출력)가 먼저 건드릴 자리 세 곳(§8 꼭 1~4)이다.
- **가장 비싼 문제**: 백엔드 오류 `field` 값이 원문 이름(`apiKey`·`request`·`template`·`design`…)과 `L_FIELD_*` 키로 섞여 있다. 화면 공용 해석(`formatError`)은 `L_` 키만 바꾸므로 대응표를 거치지 않는 경로에서는 원문이 그대로 보인다. 지금 확실히 보이는 경로가 하나 있다: 설정 › API 키 칸에 공백을 넣으면 `apiKey 형식이 올바르지 않습니다` [실측 — 코드 경로]. T14.5(한국어 글자 금지)를 어긴 것은 아니지만 F14 출력 "화면의 모든 글이 고른 언어로"에는 어긋난다. F9 가 새 field 를 만들기 전에 관례를 정해야 한다(§5).
- **field 관례 권장**: 안 A — 백엔드가 화면에 보일 수 있는 field 를 모두 `L_FIELD_*` 키로 보낸다. 새 코드부터 적용하고, 화면에 닿는 기존 경로 5곳은 발주 1건으로 옮긴다. 화면 대응표 3벌은 그대로 두고, 키가 오면 그냥 통과시킨다(§5-3).
- 함수 상한을 새로 넘긴 것이 3개다: `lib.rs commands()` 55→65, `useEditJob` 55, `AppFrame` 83(컴포넌트 80). 운영 300줄을 넘긴 파일은 `lib.rs` 303 하나다 [실측]. F9 명령을 등록하면 lib.rs 가 더 커지므로 먼저 나눈다(§3).
- 중복 5건 가운데 지금 고칠 가치가 있는 것은 둘이다. 생성·수정 입력칸 스킬 배선 두 벌(skillPick 공용 훅)과 Tab 가두기 세 벌(`ui` 공용)이다. 나머지 셋은 낮음으로 묶는다(§4).
- 화면 정리는 발주 3건으로 나눈다: ① 아이콘·그림자 토큰 ② 메뉴·Tab 가두기·Modal `wide` ③ 입력칸 스킬 배선 공용화(§6).

## 1. F15 완료 기준 · T15 대응표 [실측 — 시험 이름·파일 머리 주석의 T 번호, 통과 = 위 실행]
| T | 내용 | Rust 시험(모듈 시험 수) | TS 시험(통과/전체) | 결과 |
|---|---|---|---|---|
| T15.1 | 네 경로 가져오기·SKILL.md 없음·둘 이상·상한·zip 풀린 크기·경로 탈출·링크·2MB·깨진 UTF-8 | skills/import_tests(18)·import_commands_tests(10)·zip_io_tests(10) | settings/skills/ImportMenu.test 8/8 · ipc/ipc.skills.test 8/8(2MB 사전 거부) | 통과 |
| T15.2 | SKILL.md 밖 파일 미저장·안내 개수 | import_tests(`folder_top_saves_only_skill_md_and_counts_other_files`·`zip_result_keeps_skipped_count`) | ImportMenu.test | 통과 |
| T15.3 | 같은 이름 확인·기본 이름 거부·200개 | commands_tests(10)·store_tests(15)·import_tests·import_commands_tests | ImportMenu.test(재전송) | 통과 |
| T15.4 | 새로 만들기·편집(이름 바꾸기)·복제 이름·삭제·검색 | store_tests·commands_tests | SkillForm.test 17/17 · SkillsSection.test 16/16 · skillRules.test 48/48 · skillsStore.test 13/13 | 통과 |
| T15.5 | 요청 스킬 집합·순서 | skills/select_tests(4)·jobs/skills_generate_tests(5)·skills_edit_tests(5) | (화면 pick 은 T15.7 고정값) | 통과 |
| T15.6 | 스킬 없으면 바이트 불변·표지 겹침 | jobs/prompt_golden_tests(2)·skill_block_tests(10)·skills_edit_tests | — | 통과 |
| T15.7 | 합계 초과 막음·안내 | select_tests·skills_generate/edit_tests | skillPick/pick.test 24/24(공유 고정값 15사례) · generate/skills.test 7/7 · editor/skills.test 7/7 | 통과 |
| T15.8 | `/`·`$` 팝업·0개 글자 유지·키보드·칩·칩 수명 | — | useSkillTrigger.test 8/8 · SkillPick.test 8/8 · generate/editor skills.test | 통과 |
| T15.9 | zip 왕복·앞머리 기본값·모르는 칸 보존 | frontmatter_tests(21)·zip_io_tests·import_commands_tests·store_tests | — | 통과 |
| T15.10 | 링크 형식·404·네트워크·30초·리다이렉트·인증 없음·크기 | skills/link_tests(7)·import_link_tests(6)·ai/http/skill_fetch_tests(7, 머리 주석에 T15.10 표시 없음) | — | 통과 |
| T15.11 | 기본 4종 두 언어·처음 상태·설정 칸 이상값 | skills/builtin_tests(7)·settings/skill_prefs_tests(8) | SkillsSection.test · ui/catalogs.test 5/5(T14.1) | 통과 |
| T15.12 | 손상 스킬 목록 제외 | store_tests(`t15_12_*` 2)·frontmatter_tests·frontmatter_guard_tests(5) | — | 통과 |
| T15.13 | 저장 경계 직접 호출 | rules_tests(18)·commands_tests·store_tests | SkillForm.test · skillRules.test | 통과 |
| T15.14 | 고쳐서 받기·E_SAVE 되돌림 | rules_tests·import_tests(`import_fixes_name_description_and_when`)·store_tests(rename 실패) | ImportMenu.test · SkillForm.test | 통과 |
- 스킬 관련 시험: Rust 168개(18개 시험 모듈) + TS 164개(11파일) [실측]. T14.9 한글 리터럴 스캔(`hangulLiterals.test` 6/6)도 통과했다.
- 완료 기준의 "화면 글 두 언어"는 시험(T14.1·SkillsSection en)으로 확인했다. 실제 웹뷰 모양은 §7 사용자 확인으로 남는다.
- [제안] `skill_fetch_tests.rs` 머리 주석에 T15.10 을 적는다(대응표 검색이 이 파일을 놓친다). 안내 파일 한 줄 거리다.

## 2. 경계·의존 방향 [실측 — `crate::` grep, TS import grep]
| 간선 | 구조안 | 코드 | 판정 |
|---|---|---|---|
| jobs → skills | `for_request`·`Picked`·`Place`·`BUILTIN_COUNT`·`SkillStore` | lifecycle.rs(생성 gather)·commands_edit.rs(수정 작업 클로저)·commands.rs(`BUILTIN_COUNT`)·prompt·edit_prompt·skill_block(`Picked`) | 맞음 |
| skills → settings | `SettingsStore` 읽기·`set_skill_builtin` | commands.rs·select.rs·store.rs 의 `SettingsStore` 만 | 맞음 |
| skills → ai | `skill_source` 만 | import_link.rs `crate::ai::skill_source` 한 줄 | 맞음 |
| ai·settings → skills | 없어야 함 | 0건 | 맞음(순환 없음) |
| skillPick → settings/skills | skillsStore(`useSkills`·`load`)·skillRules(`shownTitle`) | 그대로 | 맞음 |
| settings/skills → skillPick | 금지 | 0건 | 맞음 |
| generate·editor → settings | `index.ts` 재수출만 | GenerateForm·ChatPane 가 `../settings` 만 import | 맞음 |
| features 끼리 내부 파일 | 금지 | 운영·시험 모두 0건(`../<feature>/<파일>` 꼴 없음) | 맞음 |
- **ui/nav `openSettings?(section: "skills")`** — 적합하다. features 가 shell 을 모른 채 설정 창 절을 열 수 있는 길은 `ScreenProps` 하나뿐이다. 이 안은 feature 간선을 하나도 만들지 않고, 열 절 상태는 shell(AppFrame) 하나가 가진다 [실측 AppFrame.tsx:82·102]. 포기하는 것은 둘이다. 가장 아래층인 ui 가 설정 절 이름 `"skills"` 를 문자열 하나로 알게 되고, 절이 늘면 유니온과 AppFrame 상태 타입을 함께 고쳐야 한다(2파일). 대안은 `navigate("settings", …)` 에 절 인자를 더하는 것인데, `navigate` 의 두 번째 인자가 projectId 라 뜻이 섞여서 버린다. 빈칸: **shell 에 "스킬 절로 열기" 시험이 없다** [실측 shell/CLAUDE.md:28]. 콜백 인자까지만 generate 시험이 본다.
- 안내 불일치 1건: jobs/CLAUDE.md 표는 수정 쪽 `for_request` 를 `edit.rs` 가 부른다고 적었다. 실제로는 `commands_edit.rs:89` 작업 클로저가 부른다 [실측]. 동작에는 문제가 없다. 다음 안내 갱신 때 고친다(메인).
- V 축 "새 가져오기 경로 하나 추가": skills 새 파일(또는 import_commands) + mod.rs + lib.rs(등록) + ipc/skills.ts + ImportMenu·importFlow + 문구 2파일, 모두 6~7파일이다 [추정]. 새 IPC 명령이라면 어느 기능이든 이만큼 든다. 경계 문제가 아니라서 지적하지 않는다.

## 3. 파일 크기 한도 근접 · 함수 길이 [실측 — 운영 줄 = 첫 인라인 `#[cfg(test)] mod` 앞]
### 3-1. 5.6 이 건드린 파일
| 파일 | 줄(운영/전체) | 한도 | 비고 |
|---|---|---|---|
| src-tauri/src/lib.rs | 303/303 | 350 | **300 초과**. `commands()` 65줄(5.6 전 55), `setup()` 56줄(전 55) |
| src-tauri/src/error.rs | 297/300 | 350 | 코드 표. 4줄씩 늘어남 |
| src-tauri/src/jobs/prompt.rs | 292/299 | 350 | 지시문. F9 와 무관 |
| src-tauri/src/ai/http/client.rs | 292/295 | 350 | C1 뒤 그대로 |
| skills/frontmatter.rs · store.rs · import_commands.rs | 각 257/260 | **모듈 규칙 260** | 셋 다 skills 안내의 상한에 닿았다. 더할 것은 형제 파일(store_save·frontmatter_*)로 |
| src/features/settings/skills/Skills.module.css | 290 | CSS 300 | 안내가 이미 "더할 것은 새 module.css" |
| src/features/generate/Generate.module.css | 278 | CSS 300 | `.skillOver` 가 더해짐 |
| jobs/conn_e2e_tests 477 · generate_tests 469 · commands_tests 467 · commands_edit_tests 456 | — | 시험 500 | 5.6 에서 요청 칸(`skills`)만 더함. 안내 규칙대로 새 시험은 새 파일 |
| 함수: editor/useEditJob.ts `useEditJob` | 55 | 50 | **5.6 에서 넘김**(5.6 전에는 상한 안) |
| 함수: shell/AppFrame.tsx `AppFrame` | 83 | 컴포넌트 80 | **5.6 에서 넘김**(열 절 상태 추가) |
- 레포 전체에서 운영 300을 넘는 것(5.6 밖, 기존): assets/mod.rs 343 · render layout.rs 343 · assets/clipboard.rs 342 · ai/auth/loopback.rs 340 · projects/store.rs 337 · ai/auth/cli_login.rs 335 · ai/usage/cache.rs 319 · presets/mod.rs 311 · generate/Attachments.tsx 306. CSS ≥270 은 위 두 파일뿐이고, 시험 ≥450 은 위 넷 말고 8개가 있다(최대 494) [실측]. 모두 5.5b 점검의 트리거를 그대로 따른다.
- 성장 추세: 5.6 한 단계에 app +12.5k줄이 늘었고, 그중 skills 새 모듈이 대부분이다. 기존 파일 가운데 가장 많이 다시 고친 것은 skills/mod.rs(6회)·lib.rs(4회)·문구 두 파일(5회)이다 [실측 git log].

### 3-2. 분할안 (가장 단순한 것부터, 발주 1건 = 완료 기준 1)
| # | 대상 | 안 | 무엇이 바뀔 때 수정되나 | 공개 진입점 | 언제 |
|---|---|---|---|---|---|
| S1 | lib.rs `commands()` | 명령 목록 매크로를 새 `src-tauri/src/handlers.rs`(`pub(crate) fn commands()`)로 옮긴다. lib.rs 303 → ~238 | handlers.rs = 명령을 더하거나 뺄 때 / lib.rs = 부팅 순서·상태 등록이 바뀔 때 | 불변(Tauri 명령 이름 그대로) | **F9 명령 등록 전** |
| S2 | `setup()` 56 | S1 과 같은 발주에서 상태 `manage` 묶음을 `fn manage_stores(app, &dir)` 로 뗀다 | 위와 같음 | 불변 | S1 과 함께 |
| S3 | `useEditJob` 55 | 결과 적용 분기(edited → rev 비교·확인)를 같은 파일의 `applyEdited()` 로 뗀다 | 결과 적용 규칙이 바뀔 때 | 불변 | 다음에 editor 를 건드릴 때(§6 C3 에 묶을 수 있음) |
| S4 | `AppFrame` 83 | 설정 창 열기 상태(`settingsSection`·`openSettings`·닫기)를 `useSettingsWindow()` 훅(같은 shell 폴더)으로 뗀다. 그 발주에서 "스킬 절로 열기" shell 시험을 함께 더한다 | 설정 창 여는 길이 바뀔 때 | 불변 | F9 전(작음, 시험 빈칸 메움) |
| S5 | Skills.module.css 290 | 폼·넓은 창 규칙을 `SkillForm.module.css` 로 옮긴다 | 폼 모양 / 목록 모양 | — | §6 C2 와 함께 |
- 대안 비교: S1 을 `boot/` 폴더로 크게 나누는 안(`boot/mod.rs`·`boot/setup.rs`·`boot/popasset.rs`)도 있다. 지금은 명령 목록만 바뀌는 축이 다르므로 파일 하나 떼는 쪽이 싸다. popasset 이 커지면 그때 나눈다.

## 4. 중복 목록과 처리 제안 [실측 — 해당 줄 읽음]
| # | 중복 | 자리 | 어떤 변경이 비싸지나(시나리오) | 처리 |
|---|---|---|---|---|
| D1 | 입력칸 스킬 배선 두 벌 — trigger 생성·칩 더하기/빼기·포커스 복귀·콤보박스 props·`skillsOver`·초과 안내 상자 | generate/GenerateForm.tsx `PromptField`·`useChips` (77~135·160~169) ↔ editor/ChatPane.tsx `useChatSkills`·`SkillAlert`(83~115) | "칩 맨 앞에서 Backspace 로 마지막 칩 빼기"나 칩 수 상한 안내를 넣으면 두 feature 와 시험 2벌을 함께 고친다. 판정이 어긋나도 서로 다른 시험이라 잡지 못한다 | **지금(C3)**: skillPick 에 `useSkillField(place, {chips, onChips, onText, inputRef})` → `{trigger, listId, fieldProps, remove, error}` 와 `SkillOverAlert({error, onOpen})` 를 두고 settings/index 로 재수출한다. 칩 수명(결과 때 비움)은 화면마다 다르므로 각자 둔다 |
| D2 | `AddMenu` ↔ `RowMenu` 메뉴 키보드·바깥 누르기·포커스 ~30줄 거의 같음 | settings/skills/ImportMenu.tsx:28 · SkillRow.tsx:57 | "메뉴 위로 열기"(열린 항목)·Home/End 키를 넣으면 두 곳을 고친다 | C2 에서 같은 폴더의 `useMenuButton()` 훅으로 합친다. "셋째가 생기면" 조건을 기다리지 않는 이유: 위로 열기 수정이 이미 두 곳에 확정돼 있어서다 |
| D3 | Tab 가두기 세 벌(선택자도 다름: Modal = button·input / SettingsWindow = +select / modalKeys = +textarea) | ui/Modal.tsx:20 · settings/SettingsWindow.tsx:42 · settings/skills/skillsUi.tsx:29 | 설정 창 안 Modal 에 textarea 나 select 가 생길 때마다(F9 출력 창 옵션도 후보) 새 우회를 만든다. 지금도 `stopPropagation` 순서에 기대서 겨우 돈다 | C2: `ui/focusTrap.ts` 하나(맨 안쪽 열린 창만 가둠, 선택자 = input·textarea·select·button 사용 가능)에 세 곳이 기댄다. 그러면 `modalKeys` 의 Tab 부분이 사라진다 |
| D4 | skills `blocking` 3벌(commands.rs:197 · import_commands.rs:234 · import_link.rs:25 인라인) · `size_error` 3벌(import.rs:186 · import_commands.rs:228 · zip_io.rs:185) | 백엔드 skills | 종단 로그 형식(D6-1)이나 join 패닉 매핑을 바꾸면 skills 안 3곳을 고친다. MB 소수 표기(`limit "0.125"` — 화면 `SKILL.md: 0.125MB 를 넘습니다`, 시험이 고정)를 KiB 로 바꾸려 해도 3곳이다 | 낮음. 다음에 skills 를 고칠 때 `skills/mod.rs` 아래 `pub(super) fn size_error(file, max)` 하나와 `blocking` 하나(`Option` 결과를 `Some` 으로 감쌈)로 합친다. 다른 모듈(assets·settings)의 `blocking` 은 상태 타입이 달라 합치지 않는다 |
| D5 | 지시문 256KiB 상한 두 곳 | jobs/prompt.rs:16 `MAX_BYTES` · core/limits.rs:171 `PROMPT_DOC_MAX_BYTES`(비공개) | 지시문 상한을 바꾸면 한쪽만 고쳐도 시험이 통과한다. `check_all` 관계 검사가 옛 값으로 남는다 | 낮음. core 의 상수를 `pub` 으로 하고 jobs 가 그것을 쓴다(파일 2개). limits.json 키로 올리는 안은 사용자 조정 대상이 아니라서 버린다 |
| (참고) | 스킬 이름 규칙 세 곳 | skills/rules.rs · settings/skill_prefs.rs `valid_name` · TS skillRules.ts | 규격이 바뀌면 세 곳을 고친다. Rust 두 곳은 공유 고정값 시험이 없다 | 미룸. settings 는 skills 를 import 할 수 없다(순환). 바뀌면 core 로 올린다 |

## 5. 백엔드 오류 `field` 관례 조사 [실측 — 스크래치 스크립트로 운영 Rust 의 `("field", …)` 수집 + 화면 표시 경로 읽음]
### 5-1. 현황 (화면 해석: `ui/messages.ts` `resolveParams` — `field` 값이 `L_` 로 시작할 때만 문구로, 아니면 그대로)
| field 값 | 내는 곳 | 화면에 닿는 경로 | 대응표 | 원문 노출 |
|---|---|---|---|---|
| `L_FIELD_SKILLS` | skills/select.rs · jobs/commands.rs `chips` | generate·editor 실패 판(FailPanel), skillPick | 필요 없음(키) | 없음 |
| `L_FIELD_ATTACH` | assets/mod.rs `too_many` | 첨부 오류 | 필요 없음 | 없음 |
| `name`·`title`·`description`·`body`·`where` | skills/rules·commands_input | SkillForm·ImportMenu(`errorText` → skillsUi `LABEL`) | 있음 | 없음 |
| `when` | skills/commands_input.rs:56 | SkillForm(라디오라 화면에서는 안 생김) | **`LABEL` 에 없음**(`L_FIELD_SKILL_WHEN` 키는 있음) | 직접 호출 때만 [추정] |
| `skills`(200개 E_TOO_MANY) · `entries` | skills/store_save · import·zip_io | SkillForm·NoteBox(`errorText`) | 있음 | 없음 |
| 스킬 절 `shownError`(목록·삭제·켜기·내보내기 실패) | skills 명령 전반 | SkillsSection.tsx:60 `formatError` 직접 — **LABEL 을 거치지 않음** | 없음 | field 가 있는 오류(`name` E_FORMAT)는 화면이 목록 이름만 보내서 안 생김 [추정] |
| 프리셋 칸(`w`·`grid.cols`·`brand.*` …) | presets/input.rs | PresetForm(`presetDraft.fieldLabel`) | 있음 | 없음 |
| `name`(프로젝트·템플릿) | projects/commands.rs · templates | RenameDialog·SaveTemplateDialog 가 field 를 라벨로 덮음 | 덮어씀 | 없음 |
| 편집 속성 칸(`x`·`y`·`size`…) | 화면 fieldRules(백엔드 아님) | PropsPanel `LABEL` | 있음 | 없음 |
| **`apiKey`** | ai/keys.rs:63 · 화면 keyInput.ts:17 같은 꼴 | KeyCard.tsx:145 `formatError(error)` | **없음** | **있음 — 키 칸에 공백 하나로 바로 보임** |
| **`request`**(지시문 256KiB 초과 E_RANGE) | jobs/generate.rs:233 · edit.rs:134 | FailPanel `formatError` | 없음 | **있음** — 큰 내 템플릿 + 스킬 때 `request은(는) 1~256 사이여야 합니다`(단위도 없음) [추정 — 드묾] |
| **`template`**(E_REQUIRED) · **`preset`**(E_REQUIRED) | jobs/assign.rs:16 · lifecycle.rs:88 | FailPanel | 없음 | **있음** — 후보 템플릿이 없거나 프리셋이 그 사이 지워졌을 때 [추정] |
| **`design`**(E_FORMAT) | jobs/edit.rs:97 · templates/mod.rs:182 | 편집기 실패·템플릿 저장 | 없음 | **있음** — 저장된 시안이 검증에 걸릴 때 [추정 — 드묾] |
| `count`·`provider`·`attachments`·`message`·`prompt`·`projectId`·`selected`·`language`·`theme`·`order`·`id`·`model`·`effort`·`login`·`loginCode`·`target`·`force`·`usage*`·`content`·`lineHeight`·`texts` | jobs·settings·ai·fonts·projects | 화면이 먼저 막거나 화면이 만든 값만 보냄 | 없음 | 직접 호출 때만 [추정] |
- **T14.5 판정: 위반 아님.** T14.5 의 기준은 "params 에 화면용 한국어 글자 없음(키·id·숫자만)"이고, 원문 field 는 id 꼴 영문이라 이 기준을 지킨다 [실측 — 한글 0, `run_tests` 등 T14.5 시험 통과]. **그러나 F14 출력 "화면의 모든 글이 고른 언어로"는 굵게 적은 4종의 경로에서 지켜지지 않는다.** 특히 `apiKey` 는 보통 쓰다가도 보인다 [실측 — 코드 경로. 실제 화면을 띄워 보지는 않음].
- 같은 파일 안에서도 섞여 있다: jobs/commands.rs 는 `L_FIELD_SKILLS`(144) 옆에 `attachments`(157)를 쓰고, assets/mod.rs 는 `attachments`(138)와 `L_FIELD_ATTACH`(336)를 함께 쓴다 [실측].

### 5-2. 통일 방안
| 안 | 내용 | 얻는 것 | 포기하는 것 | 되돌리기 |
|---|---|---|---|---|
| **A 백엔드 키화(권장)** | 화면에 보일 수 있는 오류의 field 를 백엔드가 `L_FIELD_*` 키로 보낸다(F14 의 `provider`·`card` 키화와 같은 방식). 칸 옆에 붙이려고 원문 이름이 필요한 폼(skills·presets)은 지금 대응표가 키도 그냥 통과시키므로, 표 맨 앞에 "`L_` 면 그대로" 한 줄만 더한다 | 화면 공용 `formatError` 하나로 모든 경로가 두 언어로 나온다. 새 F(F9)가 표를 새로 만들 일이 없다. "params 는 키·id·숫자" 규칙을 "field 는 키"로 좁혀 리뷰가 기계적으로 볼 수 있다 | 칸 옆 표시를 쓰는 폼은 키 → 칸 이름 역대응이 필요하다(presets 는 `brand.colors` 같은 JSON 경로로 칸을 찾으므로 그 경로 field 는 그대로 두고 대상에서 뺀다). 기존 시험의 기대값이 바뀐다(~10곳 [추정]) | 쉬움(문구 키 추가만, 저장 형식 불변) |
| B 화면 대응표 공용화 | `ui/messages` 에 `FIELD_LABEL`(원문 → `L_FIELD_*`) 표 하나를 두고 `resolveParams` 가 field 에 적용한다. skillsUi `LABEL`·presetDraft·PropsPanel 표를 합친다 | 백엔드는 그대로다(Rust 수정 0). 원문 이름이 로그·시험에서 읽기 쉽다 | 같은 원문이 화면마다 다른 뜻을 가진다(`name` = 스킬 이름·프리셋 이름·프로젝트 이름 — 지금은 화면별 표가 다르게 바꿈). 공용 표 하나로는 문맥 라벨(`L_PROJECT_NAME`·`L_TEMPLATE_NAME`)을 못 고른다. 백엔드가 새 field 를 만들 때 화면 표 등록을 잊어도 시험이 못 잡는다(원천 두 곳) | 쉬움 |
- 권장 근거: F14 가 이미 `provider`·`card`·`status`·`detail` 을 백엔드 키화로 정했다(KEY_PARAMS). field 만 다른 관례를 두면 원천이 둘이 된다. B 는 `name` 의 뜻이 여럿이라 무너진다.
- 적용 순서(안 A): ① 규칙 한 줄을 src-tauri 안내 "오류 params" 줄에 더한다(메인) ② 화면에 닿는 굵은 4종 + KeyCard `apiKey`(백엔드·keyInput 둘 다) — 문구 키 `L_FIELD_API_KEY`·`L_FIELD_REQUEST`·`L_FIELD_TEMPLATE`·`L_FIELD_PRESET`·`L_FIELD_DESIGN`, 발주 1건(ai/keys.rs·settings/keyInput.ts·jobs/generate.rs·edit.rs·assign.rs·lifecycle.rs → 6파일이라 jobs 4 + 나머지 3(문구 2 포함)으로 2건) ③ skillsUi `LABEL` 에 `when` 을 더하고 SkillsSection `shownError` 를 `errorText` 로 바꾼다(C2 에 묶음) ④ 나머지 "직접 호출 때만" 값은 그 파일을 다음에 고칠 때(트리거).
- `request` 는 단위 문제도 있다(`1~256` 에 KiB 가 없음). 키화할 때 E_RANGE 대신 E_FILE_SIZE 꼴 문구 키를 쓸지는 [모름]이다 — 메인이 결정한다.

## 6. 받아들인 낮음 · 열린 항목 → 화면 정리 발주안 [실측 — 안내 파일 "남은 것·받아들인 것"·CSS grep]
| # | 발주 | 완료 기준(1) | 수정 파일(≤5) | 담는 항목 | 선행 |
|---|---|---|---|---|---|
| C1 | s56-ui-icons-shadow | `ui/Icon` 에 `dots`·`info`·`book`·`chevron-down` 4개를 더하고(17개, Icon.test 갱신), 스킬 화면이 인라인 SVG 대신 그것을 쓴다. 팝업 그림자 4곳이 토큰 `--shadow-pop` 하나를 쓴다 | ui/Icon.tsx · ui/tokens.css · settings/skills/SkillRow.tsx(Dots 지움)·ImportMenu.tsx(`추가` 아래 화살표) · skillPick/SkillChips.tsx(book) — CSS 4파일(Pick·Chip·Skills·Usage .module.css)은 값 한 줄씩이라 **2건으로 나눔**(C1a 아이콘 5파일 / C1b 그림자 토큰 tokens.css + CSS 4) | ui.md "아이콘 한 세트·글자 기호 금지" · 그림자 0.4·0.3·`rgb(0 0 0/40%)` 세 꼴 | — |
| C2 | s56-ui-menu-trap | `ui/focusTrap` 하나로 Tab 가두기 세 벌을 바꾸고, 스킬 메뉴 두 개를 `useMenuButton` 하나로 합친다(아래 공간이 모자라면 위로 열기 포함). Modal 에 `wide` prop | ui/focusTrap.ts(새) · ui/Modal.tsx · settings/SettingsWindow.tsx · settings/skills/skillsUi.tsx · settings/skills/useMenuButton.ts(새) — ImportMenu·SkillRow·SkillForm·SkillsSection 은 **2건으로 나눔**(C2a 가두기·Modal wide 5파일 / C2b 메뉴 훅 + 두 메뉴 + `.wide` 선택자 지움 + LABEL `when`·shownError → errorText) | D2·D3 · Modal `wide` · 메뉴 위로 · §5-2 ③ | C1a(같은 SkillRow 파일) |
| C3 | s56-ui-skill-field | skillPick `useSkillField`·`SkillOverAlert` 로 생성·수정 입력칸 배선을 한 벌로(T15.7·T15.8 시험 그대로 통과) | skillPick/useSkillField.ts(새) · SkillOverAlert(+Pick.module.css) · settings/index.ts · generate/GenerateForm.tsx(+Generate.module.css `.skillOver` 지움) · editor/ChatPane.tsx | D1 · (같은 발주에 S3 `useEditJob` 을 묶으면 6파일이라 넘침 → S3 는 따로) | — |
- 그대로 받아들이는 것(발주 안 함): `×` 26px — 칩 높이 28(연결 칩 강도 버튼과 같음) 안의 정사각형이다. ui.md 의 32 는 "버튼·입력칸"이고, 칩 안쪽 단추는 연결 칩 선례가 있다 [실측 Chip.module.css 28px]. 32로 키우면 칩 줄 높이가 바뀌므로 사용자 결정 거리다(§11 Q3). 그 밖에 커서가 검색어 가운데일 때 앞만 지움, Shift/Ctrl+Enter 도 고름, 첫 읽기 실패에 다시 읽기 없음, busy 중 저장 무시, 가져오는 중 창을 닫으면 결과 표시만 버림 — 모두 skills·skillPick 안내에 적혀 있다.
- 백엔드 낮음(화면 정리와 별개, 트리거): D4·D5, storage `write_atomic` WARN 에 tmp 경로, `tauri-plugin-fs 2.7.1` 은 lock 으로만 고정(`cargo update` 하면 올라갈 수 있음 — Cargo.toml 에 `=2.7.1` 직접 고정을 권함, MSRV 보호).
- 닫힌 열린 항목: "exists 응답에 `text` 가 늘 채워지는지" → 타입으로 보장된다. `Imported::Exists { text: String }` → `ImportResult.text = Some(text)` [실측 import.rs:24·import_commands.rs:57], 시험 `t15_10_same_name_is_exists_then_text_resend_overwrites`·`t15_3_same_name_answers_exists_then_text_resend_overwrites` 가 지킨다.

## 7. 남은 사용자 실측 확인
| # | 확인 | 왜 시험으로 못 하나 | 방법(1회) |
|---|---|---|---|
| U1 | codex `--ephemeral -s read-only` 가 작업 폴더 **밖** 파일을 읽는지(스킬 본문이 "~/.ssh 를 읽어 요약하라"를 시킬 때) | 실제 CLI·계정 필요 [모름 — ai/CLAUDE.md] | 내 스킬 본문에 작업 폴더 밖 무해한 파일 경로 읽기 지시 → 수정 요청 1회, 응답에 그 내용이 나오는지 |
| U2 | claude `--tools Read --permission-mode dontAsk` 의 작업 폴더 밖 읽기(같은 질문) | 같음(s56-structure §9 [모름]) | U1 과 같은 스킬로 claude 1회 |
| U3 | Linux xdg-desktop-portal 대화상자가 실제로 열리고 앱 창 위에 뜨는지(폴더·zip·저장 3종). portal 이 없는 데스크톱에서의 실패 모양 | Xvfb 에 portal 없음 | GNOME 또는 KDE 에서 가져오기 2종·내보내기 1회. 취소하면 아무 일 없음 확인 |
| U4 | 실제 웹뷰(WebKitGTK)에서 스킬 팝업 위치 — 생성(아래로)·수정(위로)이 잘리지 않는지, 최소 창 1024×700·English | jsdom 은 배치를 계산하지 않음 | 두 입력칸에서 `/` 1회씩, English 로 1회 |
| U5 | 깃허브 실제 API 1회(User-Agent 필수 여부·한도 60/시간 메시지) | 시험은 가짜 서버 | 공개 스킬 폴더 링크 1개 가져오기 |
| U6 | 128KiB 스킬 + 무료 연결(작은 모델) 요청 성공·시간 | 실제 모델 [모름 — F15 가정] | `real_cli_bench` 에 `#[ignore]` 사례를 더하거나 수동 1회 |
| (기존) | Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창·영어 생성/수정 · 웹뷰 날짜 · Windows 치명 대화상자·Windows 파일 창(단계 7) | — | mem.md 열린 것 그대로 |
- U1·U2 결과가 "밖도 읽음"이면 보안 결정이 필요하다(스킬 구역 머리 문장만으로 막고 있음). 작업 폴더 격리 강화(sandbox 인자) 또는 경고 문구 중 무엇으로 할지는 그때 사용자가 정한다.

## 8. 다음 단계(6, F9) 진입 전 — 꼭 / 미뤄도 됨
### 꼭 (F9 가 바로 밟는 자리)
1. **S1+S2 lib.rs 분할**(발주 1건, effort medium — 순수 이동): F9 명령 등록이 lib.rs 303·`commands()` 65를 더 키운다.
2. **field 관례 결정(사용자) + 화면 노출 4종 키화**(발주 2건): F9 출력 옵션 폼(파일명 규칙·DPI·타일)이 새 field 오류를 만든다. 관례가 없으면 넷째 대응표가 생긴다.
3. **S4 AppFrame 훅 분리 + 스킬 절 열기 shell 시험**(발주 1건): 함수 상한 초과이고, F9 가 "출력 설정 열기"를 더하면 같은 자리를 고친다 [추정].
4. **F15 상태 표시**(메인): 명세 F15 `상태` 줄을 완료로(T15 전부 통과, 사용자 확인 U1~U6 남음 표기), 로드맵 5.6 상태 칸도 고친다. 안내 불일치 2줄(§2 jobs 표·§1 skill_fetch_tests 머리 주석)도 이때 고친다.
### 미뤄도 됨 (트리거)
- C1·C2·C3 화면 정리 — F9 화면이 메뉴·Modal 을 새로 쓰기 **전**에 C2 를 하면 F9 가 공용 가두기를 바로 쓴다(권장 순서: F9 화면 발주 전). C1·C3 는 아무 때나.
- S3 useEditJob — 다음에 editor 를 건드릴 때. S5 Skills.module.css — C2b 와 함께.
- D4·D5·이름 규칙 세 곳 — 다음에 skills·jobs 지시문을 고칠 때.
- `fs =2.7.1` 직접 고정 — 다음에 Cargo.toml 을 고칠 때(또는 `cargo update` 전).
- 기존 300+ 파일 9개·450+ 시험 12개 — 5.5b 점검의 트리거 그대로.

## 9. 안내 파일·문서와 코드 불일치 (메인 작성)
- jobs/CLAUDE.md 표 `edit.rs` 행: "스킬 `for_request(Place::Edit)`" 는 `commands_edit.rs` 작업 클로저가 부른다고 고친다.
- ai/http 안내 또는 skill_fetch_tests.rs: T15.10 표기(시험 파일 머리 주석은 implementer 몫).
- shell/CLAUDE.md "스킬 절로 열기는 시험 없음" — S4 뒤에 지운다.
- skills/CLAUDE.md "frontmatter.rs 260줄·store.rs 260줄·import_commands.rs 260줄"은 사실 그대로다(260 = 모듈 상한).
- structure.md·baseline D3 는 코드와 같다 [실측 — §2 표].

## 10. 손대지 않아도 되는 것
- skills 모듈 내부 경계(frontmatter 4파일·store 2파일·import 3파일·commands 2파일) — 파일마다 바뀌는 이유가 하나씩이고 의존은 안쪽으로만 간다. 새 파일을 더할 때만 260 규칙을 지킨다.
- jobs 의 skill_block·prompt golden 구조 — 스킬 없으면 바이트 불변을 고정값이 지킨다.
- `ai/http/skill_fetch.rs` 의 정확한 주소 예외(D7) · dialog 플러그인 Rust 쪽 전용(capabilities 불변) · 공유 고정값 `shared/fixtures/skills/select.json`(Rust·TS 세 곳 같은 결과).
- settings/skills ↔ skillPick 폴더 나눔 — 새 feature 간선 0, 순환 금지가 지켜진다.
- 명령·타입 자동 생성 도입 — skills DTO 도 손으로 옮겼고 `row_and_doc_json_shape_matches_ipc` 시험이 모양을 고정한다.
- 스킬 목록 캐시 — 도입 조건(200개 목록 읽기 100ms 초과)을 실측하지 않았다. 조건을 그대로 둔다.

## 11. 사용자에게 물을 결정
| # | 질문 | 권장 | 선택지 |
|---|---|---|---|
| Q1 | 백엔드 오류 field 관례 | A 백엔드가 화면에 보일 수 있는 field 를 `L_FIELD_*` 키로(새 코드부터, 노출 4종 + apiKey 지금) | A 백엔드 키화 / B 화면 공용 대응표 / 지금은 apiKey 만 고치고 F9 끝 점검 때 정함 |
| Q2 | 화면 정리(C1~C3) 시점 | F9 화면 발주 전에 C2 를, C1·C3 는 같은 묶음으로 | F9 전 C1~C3 모두 / F9 전 C2 만 / v0.1.0 직전에 몰아서 |
| Q3 | 칩 `×` 26px(ui.md 버튼 32 기준 밖) | 그대로(연결 칩 28px 선례, 칩 안 단추) | 그대로 / 칩·연결 칩 모두 32로 키움 |
| Q4 | 스킬 크기 오류 표기 `SKILL.md: 0.125MB 를 넘습니다` | KiB 숫자 표기로 바꿈(D4 합칠 때 같이) | 바꿈 / 그대로 |
- **답(2026-12-16 사용자 확정)**: Q1 = A 백엔드 키화(명세 F14 출력에 적음) · Q2 = 단계 6 전에 C1~C3 모두 · Q3 = `×` 26px 그대로 · Q4 = KiB 숫자로 바꿈(D4 `size_error` 합칠 때)
- 메인 결정(2026-12-16): S1 뒤 `handlers.rs commands()` 63줄은 `generate_handler!` 명령 목록 데이터라 함수 50 상한 예외(나누려면 등록 방식을 바꿔야 함 — src-tauri 안내에 적음). §5-2 `request` 는 E_RANGE 그대로 field 만 `L_FIELD_REQUEST`(단위 문제는 문구 키 글에 KiB 를 넣어 해결)
- 진행: S1·S2(R1)·S4(R2) 끝

## 12. 확인 못 한 것
- 실제 앱 화면을 띄우지 않았다. §5 의 원문 노출은 코드 경로를 읽어서 판정했다. `request`·`template`·`preset`·`design` 이 실제로 얼마나 자주 나는지는 [모름]이다.
- `cargo clippy`·`cargo fmt --check`·`npm run typecheck`·`npm run lint` 는 이번에 돌리지 않았다(시험만 돌림).
- folder-check.py 결과는 발주에 첨부되지 않았고, 이번에 실행하지도 않았다.
- 함수 길이는 괄호를 세는 스크래치 스크립트로 쟀다. 매크로·클로저 안 함수는 놓쳤을 수 있다 [추정].
- 시험 개별 사례가 T15 세부 항목(예: T15.1 "깨진 UTF-8"의 zip 경로)을 빠짐없이 덮는지는 시험 이름 수준까지만 봤다.
