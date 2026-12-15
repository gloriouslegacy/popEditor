# app/src-tauri/src/skills — 스킬 (F15, 단계 5.6)
역할: 스킬(AI 작업 설명서) 파일 형식·칸 검사·저장·가져오기·내보내기·요청에 넣을 스킬 고르기. SKILL.md 앞머리 규칙·이름 규칙·가져오기 경로·기본 스킬이 바뀔 때 수정된다
설계: docs/nav-drafts/s56-structure.md(§1 경계·§2 앞머리·이름·§7 발주표) · docs/nav-drafts/s56-precheck.md · docs/design/baseline.md D3·D5·D7 · 명세 F15
공개 진입점(지금, 부르는 곳 생기기 전이라 mod.rs 의 `mod` 선언에 `expect(dead_code)` — 쓰는 발주가 지움): `frontmatter`(`split(bytes) -> (front, body)`·`join`·`read(front) -> Meta`·`write(front, &Meta)`·`Meta{name, description, title, when, place, enabled}`·`When`·`Where`·`FrontError{Missing, Unclosed, TooLarge, BadUtf8, Broken(원인)}`) · `rules`(`check(&Meta, body)`·`fix_on_import(Meta) -> (Meta, fixed)`·`BUILTIN_NAMES`). 명령 `skills_*` 는 B6·B7c·B8c 에서
의존
- 들어오는 것: (예정) boot(명령·상태)·jobs(`for_request`)
- 나가는 것: error(AppError·ErrorCode)·popeditor_core::limits(스킬 13키) · (예정) storage·settings(`set_skill_builtin`·`builtin_enabled` 만)·ai(`skill_source` 받기만)·zip·tauri-plugin-dialog(명령 경계만)
- 금지: 네트워크 직접(깃허브는 ai/http/skill_fetch.rs 경유), YAML 크레이트, 스크립트 저장·실행, `#[cfg]`, 오류 params 에 사용자 값(F14 — 키·숫자만)

| 파일 | 역할 |
|---|---|
| frontmatter.rs | `split`: 맨 앞 BOM 떼고 `---` 블록 나눔, 크기(`skillFrontmatterMaxBytes` 64KiB) 먼저·UTF-8 다음, 앞머리 CRLF → LF(본문은 원문). `read`: name·description 필수, metadata 아래 `popeditor-title`·`-when`(auto/manual)·`-where`(generate,edit)·`-enabled`(true/false) 문자열, 없거나 이상하면 기본값 + WARN(키 이름만). `write`: 다시 읽어 값이 달라지는 우리 칸만 `key: "…"` 한 줄로 바꾸고 나머지 줄은 바이트 그대로, 없던 칸은 metadata 끝에. 259줄 — 고치기 전에 나눔 |
| frontmatter_lines.rs · frontmatter_guard.rs | 줄 훑기·키 위치·블록 범위 / 앞머리 줄 허용 목록(머리 `//!` 주석이 원천): 빈 줄·주석·`키: 값`·`- 값` 만, 들여쓰기 스페이스만(블록 밖 탭 거부), 키 `[A-Za-z0-9_.-]+`, 값 = 빈 값·블록 머리·한 줄 따옴표·한 줄에서 닫히고 따옴표 밖 `&*!` 없는 흐름 꼴·평문. 별칭·앵커·태그·병합 키·복합 키·여러 줄 흐름·홑 `\r`·U+0085·U+2028/9 거부(애매하면 거부, 메인 결정 2026-12-15 — 예외 덧대기 방식이 세 번 구멍을 남겨 허용 목록으로 바꿈) |
| frontmatter_values.rs | 값 꼴 읽기(평문·`' '`·JSON 이스케이프만 받는 `" "`·`|`/`>` 블록)·`quote`(제어 문자·U+0085·U+2028/9·U+FEFF 이스케이프)·`parse_where`. 공백 자르기는 스페이스만 |
| rules.rs | `check`: 이름 형식 `^[a-z0-9]+(-[a-z0-9]+)*$` ≤64(E_FORMAT example `L_SKILL_NAME_EXAMPLE`)·Windows 장치 이름(example `L_SKILL_NAME_RESERVED`)·기본 4종 이름(E_DUP_NAME)·제목 trim 1~60자·설명 0~200자·제목·설명 제어/방향 제어 문자(E_FORMAT example `L_SKILL_TEXT_EXAMPLE`)·본문 1~64KiB(E_RANGE). field = IPC 칸 이름(name·title·description·body, 화면이 라벨 키로). `fix_on_import`: 이름 소문자·허용 밖 → `-`·64자·비면 `skill`, 설명 200자, 금지 글자 뺌, 제목이 이름이면 60자로, 스스로 쓰기 → 부를 때만. 이름 규칙은 settings/skill_prefs.rs 와 같은 값을 따로 가짐 |
| *_tests.rs | frontmatter_tests·frontmatter_guard_tests(T15.9 보존·T15.12 깨짐 표 — 사례마다 원인 문구 비교, 오탐 없음 목록) · rules_tests(T15.13·T15.14) |
규칙
- 외부 입력(폴더·zip·붙여넣기·링크)은 크기·개수 먼저, `unwrap`·인덱싱·바이트 슬라이스 금지. 앞머리 오류 → 파일 이름을 아는 호출자가 E_FILE_SIZE(TooLarge)·E_FILE_BROKEN(그 밖)
- 앞머리 허용 꼴을 넓히려면 보안 검토(security-reviewer)를 함께 받는다. 정상 파일을 더 막는 쪽은 받아들임
- 파일 ≤260(지금 frontmatter.rs 259)·시험 ≤500·함수 ≤50. 동시 발주가 있으면 바꾼 파일만 rustfmt
테스트: `cargo test -p popeditor --lib skills::` — T15.9·T15.12·T15.13·T15.14
