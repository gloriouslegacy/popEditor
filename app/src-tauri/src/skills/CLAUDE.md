# app/src-tauri/src/skills — 스킬 (F15, 단계 5.6)
역할: 스킬(AI 작업 설명서) 파일 형식·칸 검사·기본 스킬·저장·가져오기(폴더·zip·붙여넣기·깃허브 링크)·내보내기·요청에 넣을 스킬 고르기. SKILL.md 앞머리 규칙·이름 규칙·가져오기 경로·기본 스킬이 바뀔 때 수정된다
설계: docs/nav-drafts/s56-structure.md(§1 경계·§2 앞머리·이름·§7 발주표) · docs/nav-drafts/s56-precheck.md · docs/design/baseline.md D3·D5·D7 · 명세 F15
공개 진입점(부르는 곳 생기기 전이라 mod.rs 의 `mod` 선언마다 `expect(dead_code)` — 쓰는 발주가 지움): `frontmatter`(`split`·`join`·`read`·`write`·`Meta`·`When`·`Where`·`FrontError`) · `rules`(`check`·`check_fields`(기본 이름 거부만 뺌, builtin 만)·`fix_on_import`) · `builtin`(`BUILTIN_NAMES`·`all()`·`get(name)` 대소문자 무시·`Builtin`) · `link`(`parse(link) -> GithubPath{owner, repo, branch, folder}`) · `zip_io`(`read_zip(bytes) -> ZipFound{skill_md, skipped}`·`write_zip(name, skill_md) -> Result<Vec<u8>>`) · `store`(`SkillStore::new(data_dir)`·`list`·`get`·`exists`·`save(meta, body, old_name)`·`delete`·`set_enabled` → `Skill{meta, body, builtin}`). 명령 `skills_*` 는 B6·B7c·B8c 에서
의존
- 들어오는 것: (예정) boot(명령·상태)·jobs(`for_request`)
- 나가는 것: error·storage(`write_atomic`)·settings(`SettingsStore` 읽기·`set_skill_builtin` — 기본 4종 이름만 넘김)·popeditor_core::limits(스킬 13키·`linkUrlMaxBytes`)·zip·flate2(`rust_backend` 직접 고정) · (예정) ai(`skill_source` 받기만)·tauri-plugin-dialog(명령 경계만)
- 금지: 네트워크 직접(깃허브는 ai/http/skill_fetch.rs 경유), YAML·URL 크레이트, 디스크에 zip 풀기, `remove_dir_all`, 스크립트 저장·실행, `#[cfg]`(시험 본문의 unix 전용 검사만 예외), 오류 params·로그에 사용자 값·이름·경로(F14 — 키·숫자·고정 글자만)
| 파일 | 역할 |
|---|---|
| frontmatter.rs | `split`(BOM 뗌·64KiB 먼저·UTF-8·앞머리 CRLF → LF, 본문 원문)·`read`(name·description 필수, metadata `popeditor-title`·`-when`·`-where`·`-enabled`, 이상하면 기본값 + WARN 키 이름만)·`write`(달라지는 우리 칸만 `key: "…"` 한 줄, 나머지 바이트 그대로). 259줄 — 고치기 전에 나눔 |
| frontmatter_lines.rs · frontmatter_guard.rs · frontmatter_values.rs | 줄 훑기·블록 범위 / 앞머리 줄 허용 목록(guard 머리 `//!` 가 원천): 빈 줄·주석·`키: 값`·`- 값`, 스페이스 들여쓰기, 키 `[A-Za-z0-9_.-]+`, 값 = 빈 값·블록 머리·한 줄 따옴표·한 줄 흐름(따옴표 밖 `&*!` 없음)·평문. 별칭·태그·병합·복합 키·여러 줄 흐름·빈 값 아래 따옴표/흐름/블록·홑 `\r`·U+2028/9 거부(애매하면 거부, 메인 결정 2026-12-15) / 값 꼴·`quote` 이스케이프 |
| rules.rs | 이름 `^[a-z0-9]+(-[a-z0-9]+)*$` ≤64(example `L_SKILL_NAME_EXAMPLE`)·장치 이름(`L_SKILL_NAME_RESERVED`)·기본 이름(E_DUP_NAME)·제목 1~60자·설명 0~200자·제목·설명 제어/방향 문자(`L_SKILL_TEXT_EXAMPLE`)·본문 1~64KiB. field = IPC 칸 이름. 고쳐 받기: 이름 정리·비면 `skill`·설명 200·금지 글자 뺌·이름 제목 60·스스로 쓰기 → 부를 때만. 이름 규칙은 settings/skill_prefs.rs 와 같은 값을 따로 가짐 |
| builtin.rs · resources/skills/<이름>.md | 기본 4종(copy-polish·sale-copy·event-notice·english-polish) `include_str!` → 첫 사용 때 split·read·check_fields 확인(실패 panic, 시험이 먼저 잡음). 앞머리 description 영어 한 줄(en 설명 문구와 같음), 본문 한국어 할 일·지킬 것·하지 말 것. 처음 켬·부를 때만·둘 다 |
| link.rs | `https://github.com/<owner>/<repo>/tree/<branch>/<folder…>` 만(스킴·호스트 대소문자 무시), 조각 `[A-Za-z0-9._-]`·`.`/`..` 거부, 브랜치는 첫 조각, `linkUrlMaxBytes`, 거부는 E_SKILL_LINK(params 없음). 같은 규칙이 ai/http/skill_fetch.rs 에 방어로 복제됨 — 함께 바꿈 |
| zip_io.rs | 50MB → EOCD 직접 읽어 항목 수·zip64 표지 검사(크레이트가 찾는 범위를 넉넉히 덮어 후보 모두) → 열기 → 같은 이름 거부 → 항목 수 다시 → 모든 항목 경로·링크·암호·압축 방식 → SKILL.md(맨 위·한 폴더 아래, 하나만) 하나만 상한+1 까지 풀며 셈. 쓰기는 `<name>/SKILL.md` stored·고정 시각 |
| store.rs · store_save.rs | `skills/<이름>/SKILL.md`. 목록 = 기본 4종 + 내 스킬 폴더 이름순(링크 아닌 폴더·SKILL.md 보통 파일·크기 먼저·split/read/check 통과·폴더 이름 == name 만, 아니면 빼고 WARN 개수·까닭만). SKILL.md 없는 껍데기 폴더는 세지 않고 같은 이름 저장 때 다시 씀. 저장: 기본 대상 E_READONLY → check → 같은 이름(대소문자 무시) E_DUP_NAME → 새로 만들 때 200개(실제 폴더 수) E_TOO_MANY → 옛 앞머리는 `write` 로 우리 칸만. 이름 바꾸기 = 새 폴더 쓰기 → 옛 삭제, 실패면 새것만 되돌림 E_SAVE. 쓰기 작업은 Mutex 하나, 읽기는 락 밖. 없으면 None(B6 가 코드) |
| *_tests.rs | frontmatter·frontmatter_guard(T15.9·T15.12) · rules(T15.13·T15.14) · builtin(T15.11) · link(T15.10 형식) · zip_io(T15.1 zip·T15.9 왕복) · store(T15.3·T15.4·T15.9·T15.12·T15.13) |
규칙
- 외부 입력은 크기·개수 먼저, `unwrap`·인덱싱·바이트 슬라이스 금지. 앞머리 오류 → 호출자가 E_FILE_SIZE(TooLarge)·E_FILE_BROKEN. 허용 꼴을 넓히려면 security-reviewer 함께, 정상 파일을 더 막는 쪽은 받아들임. 받아들인 것: 검사 뒤 열기 TOCTOU(같은 사용자 권한)·`skills/` 폴더 수 상한 없음
- 파일 ≤260·시험 ≤500·함수 ≤50. 동시 발주가 있으면 바꾼 파일만 rustfmt, mod.rs 는 Edit 직전에 다시 읽고 자기 줄만
테스트: `cargo test -p popeditor --lib skills::`
