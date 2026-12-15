# app/src-tauri/src/skills — 스킬 (F15, 단계 5.6)
역할: 스킬(AI 작업 설명서) 파일 형식·칸 검사·기본 스킬·저장·가져오기(폴더·zip·붙여넣기·깃허브 링크)·내보내기·요청에 넣을 스킬 고르기. SKILL.md 앞머리 규칙·이름 규칙·가져오기 경로·기본 스킬이 바뀔 때 수정된다
설계: docs/nav-drafts/s56-structure.md(§1 경계·§2 앞머리·이름·§7 발주표) · docs/nav-drafts/s56-precheck.md · docs/design/baseline.md D3·D5·D7 · 명세 F15
공개 진입점(부르는 곳 생기기 전이라 mod.rs 의 `mod` 선언마다 `expect(dead_code)` — 쓰는 발주가 지움): `frontmatter`(`split`·`join`·`read`·`write`·`Meta`·`When`·`Where`·`FrontError`) · `rules`(`check`·`check_fields`(기본 이름 거부만 뺌, builtin 만)·`fix_on_import`) · `builtin`(`BUILTIN_NAMES`·`all()`·`get(name)` 대소문자 무시·`Builtin{name, title_key, desc_key, front, body}`) · `link`(`parse(link) -> GithubPath{owner, repo, branch, folder}`) · `zip_io`(`read_zip(bytes) -> ZipFound{skill_md, skipped}`·`write_zip(name, skill_md) -> Result<Vec<u8>>`). 명령 `skills_*` 는 B6·B7c·B8c 에서
의존
- 들어오는 것: (예정) boot(명령·상태)·jobs(`for_request`)
- 나가는 것: error·popeditor_core::limits(스킬 13키·`linkUrlMaxBytes`)·zip(deflate 읽기·stored 쓰기)·flate2(`rust_backend` 직접 고정) · (예정) storage·settings(`set_skill_builtin`·`builtin_enabled` 만 — 기본 4종 이름만 넘김)·ai(`skill_source` 받기만)·tauri-plugin-dialog(명령 경계만)
- 금지: 네트워크 직접(깃허브는 ai/http/skill_fetch.rs 경유), YAML·URL 크레이트, 디스크에 zip 풀기, 스크립트 저장·실행, `#[cfg]`, 오류 params 에 사용자 값·이름·경로(F14 — 키·숫자·고정 글자만)
| 파일 | 역할 |
|---|---|
| frontmatter.rs | `split`(BOM 뗌·64KiB 먼저·UTF-8·앞머리 CRLF → LF, 본문 원문)·`read`(name·description 필수, metadata `popeditor-title`·`-when`·`-where`·`-enabled`, 이상하면 기본값 + WARN 키 이름만)·`write`(달라지는 우리 칸만 `key: "…"` 한 줄, 나머지 바이트 그대로). 259줄 — 고치기 전에 나눔 |
| frontmatter_lines.rs · frontmatter_guard.rs · frontmatter_values.rs | 줄 훑기·블록 범위 / 앞머리 줄 허용 목록(guard 머리 `//!` 가 원천): 빈 줄·주석·`키: 값`·`- 값`, 스페이스 들여쓰기, 키 `[A-Za-z0-9_.-]+`, 값 = 빈 값·블록 머리·한 줄 따옴표·한 줄 흐름(따옴표 밖 `&*!` 없음)·평문. 별칭·태그·병합·복합 키·여러 줄 흐름·빈 값 아래 따옴표/흐름/블록·홑 `\r`·U+2028/9 거부(애매하면 거부, 메인 결정 2026-12-15 — 예외 덧대기가 세 번 구멍을 남겨 허용 목록으로) / 값 꼴·`quote` 이스케이프 |
| rules.rs | 이름 `^[a-z0-9]+(-[a-z0-9]+)*$` ≤64(example `L_SKILL_NAME_EXAMPLE`)·장치 이름(`L_SKILL_NAME_RESERVED`)·기본 이름(E_DUP_NAME)·제목 1~60자·설명 0~200자·제목·설명 제어/방향 문자(`L_SKILL_TEXT_EXAMPLE`)·본문 1~64KiB. field = IPC 칸 이름. 고쳐 받기: 이름 정리·비면 `skill`·설명 200·금지 글자 뺌·이름 제목 60·스스로 쓰기 → 부를 때만. 이름 규칙은 settings/skill_prefs.rs 와 같은 값을 따로 가짐 |
| builtin.rs · resources/skills/<이름>.md | 기본 4종(copy-polish·sale-copy·event-notice·english-polish) `include_str!` → 첫 사용 때 split·read·check_fields 확인(실패 panic, 시험이 먼저 잡음). 앞머리 description 은 영어 한 줄(en 설명 문구와 같음), 본문 한국어 할 일·지킬 것·하지 말 것(JSON 형식·필수 문구·사실 지어내기 금지는 지시문에 맡김). 처음 켬·부를 때만·둘 다 |
| link.rs | `https://github.com/<owner>/<repo>/tree/<branch>/<folder…>` 만(스킴·호스트 대소문자 무시), 조각 `[A-Za-z0-9._-]`·`.`/`..` 거부(그래서 `%?#@:` 막힘), 브랜치는 첫 조각, `linkUrlMaxBytes`, 거부는 E_SKILL_LINK(params 없음) |
| zip_io.rs | 50MB → EOCD 직접 읽어 항목 수·zip64 표지 검사(크레이트가 찾는 범위를 넉넉히 덮어 후보 모두) → 열기 → 같은 이름 거부 → 항목 수 다시 → 모든 항목 경로·링크·암호·압축 방식 → SKILL.md(맨 위·한 폴더 아래, 하나만) 하나만 상한+1 까지 풀며 셈. 쓰기는 `<name>/SKILL.md` stored·고정 시각 |
| *_tests.rs | frontmatter·frontmatter_guard(T15.9·T15.12 원인 문구 비교) · rules(T15.13·T15.14) · builtin(T15.11) · link(T15.10 형식) · zip_io(T15.1 zip·T15.9 왕복) |
규칙
- 외부 입력은 크기·개수 먼저, `unwrap`·인덱싱·바이트 슬라이스 금지. 앞머리 오류 → 호출자가 E_FILE_SIZE(TooLarge)·E_FILE_BROKEN. 허용 꼴을 넓히려면 security-reviewer 함께, 정상 파일을 더 막는 쪽은 받아들임
- 파일 ≤260·시험 ≤500·함수 ≤50. 동시 발주가 있으면 바꾼 파일만 rustfmt, mod.rs 는 Edit 직전에 다시 읽고 자기 줄만
테스트: `cargo test -p popeditor --lib skills::`
