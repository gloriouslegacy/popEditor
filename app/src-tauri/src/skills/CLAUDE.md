# app/src-tauri/src/skills — 스킬 (F15, 단계 5.6)
역할: 스킬(AI 작업 설명서) 파일 형식·칸 검사·기본 스킬·저장·가져오기(폴더·zip·붙여넣기·깃허브 링크)·내보내기·요청에 넣을 스킬 고르기. SKILL.md 앞머리 규칙·이름 규칙·가져오기 경로·기본 스킬이 바뀔 때 수정된다
설계: docs/nav-drafts/s56-structure.md(§1 경계·§1-2 IPC·§2 앞머리·이름·§3 요청·§7 발주표·§9 보안) · docs/nav-drafts/s56-precheck.md(§4 dialog) · docs/nav-drafts/s56-review.md(끝 점검 D4) · docs/design/baseline.md D3·D5·D7 · 명세 F15
공개 진입점: 명령 `skills_list`·`skills_get`(없으면 null)·`skills_save`(인자 `skill` 하나 → `SaveOutcome{status: saved|exists, row?}`)·`skills_delete`(멱등)·`skills_set_enabled`(없으면 null)·`skills_import_folder(overwrite)`·`skills_import_zip(overwrite)`(대화상자, 취소 null)·`skills_import_text`(raw 본문 + `x-overwrite: 0|1`, 2MB 먼저)·`skills_import_link(link, overwrite)`(null 없음, 원문 길이 먼저)·`skills_export(name, language)`(저장 대화상자 → `{status: saved, file}`|null) — `SkillRow`·`ImportResult{status: saved|exists, name, row?, text?, skipped, fixed}` camelCase. jobs 용: `SkillStore`·`for_request`·`Place`·`Picked`·`BUILTIN_COUNT`. 모듈 안: `store`(`save`·`save_imported`·`file_text`(앞머리 원문 그대로)) · `import`(`import_folder`·`import_text`·`import_zip` → `ImportOutcome` — exists 면 화면이 `text` 를 overwrite 로 다시 보내고 첫 응답의 skipped·fixed 로 안내) · `select`(공유 고정값 `app/shared/fixtures/skills/select.json`) · `frontmatter`·`rules`·`builtin`·`link`·`zip_io`
의존
- 들어오는 것: boot(명령·`SkillStore` manage·dialog 플러그인 등록) · jobs(`for_request`·`Picked`·`Place`·`BUILTIN_COUNT`)
- 나가는 것: error·storage(`write_atomic`)·settings(`SettingsStore` 읽기·`set_skill_builtin` — 기본 4종 이름만)·popeditor_core::limits·zip·flate2·ai(`skill_source::fetch` — import_link 만)·tauri-plugin-dialog(`=2.8.4` xdg-portal, Rust `blocking_pick_*`·`blocking_save_file` 만, spawn_blocking 안·메인 창 부모 — 2026-12-16 사용자 확정)
- 금지: 네트워크 직접(깃허브는 ai/http/skill_fetch.rs), YAML·URL 크레이트, 디스크에 zip 풀기, 운영 코드 `remove_dir_all`(시험 TempDir 은 예외), 스크립트 저장·실행, `#[cfg]`(시험 본문 unix 검사만 예외), 오류 params·로그에 사용자 값·이름·경로·링크, capabilities 에 dialog·fs 권한(JS 대화상자 금지 — `window.alert`·`confirm` 도 쓰지 않음)
| 파일 | 역할 |
|---|---|
| mod.rs | 공용 `size_error(file, max)`(1MiB 미만 상한 → E_FILE_SIZE_KIB 정수 KiB, 이상 → E_FILE_SIZE MB — ai/http/skill_fetch.rs 가 같은 규칙을 복제, 함께 바꿈) · `blocking(app, op, level, cancelled, f)`(spawn_blocking·종단 로그 한 줄 D6-1, 목록·조회 DEBUG·나머지 INFO, 대화상자 명령은 `Option::is_none` 으로 `result=cancelled`, join 패닉 E_IPC `skills_<op>`) |
| frontmatter.rs (+ _lines·_guard·_values) | `split`(BOM 뗌·64KiB 먼저·UTF-8·앞머리 CRLF → LF)·`read`(name·description 필수, metadata `popeditor-title`(60자 넘으면 글자 단위로 자름)·`-when`·`-where`·`-enabled`, 이상하면 기본값 + WARN 키 이름만)·`write`(달라지는 우리 칸만 한 줄, 나머지 바이트 그대로). 줄 허용 목록은 guard 머리 `//!` 가 원천(애매하면 거부). frontmatter.rs 260줄 — 고치기 전에 나눔 |
| rules.rs | 이름 `^[a-z0-9]+(-[a-z0-9]+)*$` ≤64·장치 이름·기본 이름(E_DUP_NAME)·제목 1~60자·설명 0~200자·제어/방향 문자·본문 1~64KiB. 고쳐 받기: 이름 정리·비면 `skill`·설명 200·금지 글자 뺌·제목 60·스스로 쓰기 → 부를 때만. 화면 `features/settings/skills/skillRules.ts` 가 같은 판정·순서(함께 바꿈) |
| builtin.rs · resources/skills/ | 기본 4종 `include_str!`, 첫 사용 때 check_fields(실패 panic, 시험이 먼저 잡음). 처음 켬·부를 때만·둘 다 |
| link.rs · zip_io.rs | 깃허브 폴더 링크 형식(조각 `[A-Za-z0-9._-]`, skill_fetch 와 같은 규칙 — 함께 바꿈) / zip: 50MB → EOCD 직접 읽어 항목 수·zip64 → 같은 이름 거부 → 모든 항목 경로·링크·암호·방식 → SKILL.md 하나만 풀며 셈, 쓰기 stored |
| store.rs · store_save.rs | 목록 = 기본 4종 + 내 스킬 폴더 이름순(손상 빼고 WARN 개수만), 껍데기 폴더는 세지 않고 다시 씀. 저장: 기본 대상 E_READONLY → check → 같은 이름 E_DUP_NAME → 새로 만들 때 200개(E_TOO_MANY field 원문 `skills` — 화면은 `LABEL` 표로 바꿈) → 쓸 앞머리 상한 재검사(`size_error`). 이름 바꾸기 = 새로 쓰기 → 옛 삭제, 실패면 새것만 되돌림. 쓰기 Mutex 하나, 읽기 락 밖. store.rs 260줄 — 더할 것은 store_save.rs 로 |
| commands.rs · commands_input.rs | 명령 5개(공용 `blocking`), IPC 입력 길이·개수를 store 전에, 다른 이름으로 덮어쓰기 = 대상 저장 → 원본 삭제 |
| import.rs · import_commands.rs · import_link.rs | 폴더(링크·특수 파일 안 따라감, 항목 5,000, SKILL.md 맨 위·한 폴더 아래 하나)·붙여넣기 2MB 먼저·zip 결과 → split → read → fix_on_import → 같은 이름이면 Exists → overwrite 면 교체 저장 / 대화상자 명령: 고른 zip 은 일반 파일·크기 먼저·상한+1 만 읽기, 내보내기 기본 스킬은 `text_in(language)` 제목·설명, 없는 스킬은 대화상자 전에 E_FILE_BROKEN, 쓰기 `write_atomic`, 대화상자는 `pick` 클로저 주입 / 링크: 원문 길이 → link::parse → fetch(락 밖) → import_text, 받기도 클로저 주입(시험은 네트워크 없이). import_commands.rs 242줄 |
| select.rs | 켜짐+쓰는 곳 맞는 자동 스킬(목록 순) 뒤에 칩(고른 순), ASCII 대소문자 무시 중복 제거, 칩이 없음·꺼짐·쓰는 곳 다름 → E_FORMAT{field `L_FIELD_SKILLS`, example `L_SKILL_CHIP_EXAMPLE`}가 합계보다 먼저, 본문 합 `skillsRequestMaxBytes` 넘으면 E_SKILL_TOTAL{limit KiB} |
| *_tests.rs | T15.1·T15.2·T15.3·T15.4·T15.5·T15.7·T15.9~T15.14 (파일 머리 주석에 대응) |
규칙
- 외부 입력은 크기·개수 먼저, `unwrap`·인덱싱·바이트 슬라이스 금지. 허용 꼴을 넓히려면 security-reviewer 함께, 정상 파일을 더 막는 쪽은 받아들임. 받아들인 것: 검사 뒤 열기 TOCTOU·`skills/` 폴더 수 상한 없음·링크 받기 취소 없음(30초)
- 화면에 보일 오류 field 는 `L_FIELD_*` 키(T14.5). 크기 오류는 `size_error` 하나로(KiB 표기 2026-12-16 사용자 확정). 파일 ≤260·시험 ≤500·함수 ≤50. 동시 발주가 있으면 바꾼 파일만 rustfmt, mod.rs 는 Edit 직전에 다시 읽고 자기 줄만
테스트: `cargo test -p popeditor --lib skills::`
