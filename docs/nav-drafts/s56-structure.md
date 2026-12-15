# 단계 5.6 구조안 — 스킬 (F15) (초안, architect 2026-12-15)

근거: 명세 F15(확정 2026-12-15) · 사전 확인 `s56-precheck.md` · 5.5b 끝 점검 `s55b-review.md` §5 S3·§6·§8 · baseline D1~D7 · 모듈 안내(src-tauri·jobs·assets·settings·ai·ai/http, ipc·ui·features/settings·generate·editor).
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 결정마다 **포기하는 것**을 함께 적는다. 되돌리기 어려운 것은 **(되돌리기 어려움)**.

## 0. 결론 (메인이 읽을 칸)
- 백엔드 새 모듈 `skills`(저장·가져오기·내보내기·기본 4종·요청에 넣을 스킬 고르기). 새 가로 의존은 셋이다: `jobs → skills`, `skills → settings`(기본 스킬 켜기 칸), `skills → ai`(깃허브 받기 함수 하나). D3 표에 행 1개와 절 1개를 더한다.
- 깃허브 HTTPS 는 **`ai/http/skill_fetch.rs`**(새 정확 주소 예외, 호스트 `api.github.com` 하나)에서 한다. skills 가 reqwest 를 직접 쓰는 안은 버렸다. D7 "네트워크는 ai 안에서만(예외 update)"이 2026-12-10 사용자 확정이고, 직접 쓰면 client.rs 의 rustls·마감·취소·상한 코드가 겹친다.
- 앞머리는 크레이트 없이 줄 단위로 처리한다. 모르는 줄은 바이트 그대로 보존한다. 앱 칸은 `metadata` 아래 `popeditor-title`·`popeditor-when`(`auto`|`manual`)·`popeditor-where`(`generate,edit`)·`popeditor-enabled`(`true`|`false`)이고, 값은 모두 문자열이다 **(되돌리기 어려움 — 저장 파일 형식)**.
- 지시문의 스킬 구역은 새 파일 `jobs/skill_block.rs` 에서 만들고 prompt.rs·edit_prompt.rs 는 자리 하나만 받는다. 스킬이 없으면 빈 글이다. 첫 발주에서 S3 `prepare` 나누기와 **현재 지시문 바이트 고정 시험**을 함께 한다.
- 화면은 `features/settings/skills/`(관리 절)와 `features/settings/skillPick/`(입력칸 `/`·`$` 팝업·칩)로 둔다. generate·editor 는 이미 쓰는 `settings/index.ts` 로만 가져온다(새 feature 간선 0).
- 남은 문제 중 가장 비싼 것: ① 파일·폴더 고르기·저장 대화상자가 앱에 아직 없다(새 크레이트 결정 Q1) ② 가져온 공개 스킬이 `popeditor-when: auto` 를 품고 들어오면 모든 요청에 몰래 들어간다(보안 Q2) ③ ai/http/client.rs 가 348줄이라 받기 함수를 붙이기 전에 나눠야 한다.
- 구현 발주는 **30건**(백엔드 19 — C1 포함·목업 1·화면 10)이고, 그 밖에 runner 사전 확인 1건과 documenter 문서 1건이 있다. 순서는 §7.

## 1. 백엔드 `skills` 모듈

### 1-1. 경계·파일 (파일마다 "무엇이 바뀔 때 수정되는가")
| 파일 | 수정되는 때 | 예상 줄 |
|---|---|---|
| `skills/mod.rs` | 공개 진입점·재수출 | ~60 |
| `skills/frontmatter.rs`(+`_tests`) | 앞머리 줄 규칙(키 이름·인용·블록 값·별칭 거부) | ~220 |
| `skills/rules.rs`(+`_tests`) | 칸 규칙(이름 정규식·예약 이름·길이)·가져올 때 고쳐 받기 | ~150 |
| `skills/builtin.rs` + `resources/skills/<이름>.md` 4개 | 기본 스킬 구성·본문 | ~90 |
| `skills/store.rs`(+`_tests`) | 데이터 폴더 `skills/<이름>/SKILL.md` 목록·읽기·저장·이름 바꾸기·삭제·200개 | ~260 |
| `skills/commands.rs`(+`_tests`) | 관리 명령·DTO | ~200 |
| `skills/import.rs`(+`_tests`) | 폴더 훑기·붙여넣기 읽기, 가져오기 공통 흐름(파싱 → 고쳐 받기 → 같은 이름 → 저장) | ~230 |
| `skills/zip_io.rs`(+`_tests`) | zip 읽기(메모리, 풀며 셈)·내보내기 zip 쓰기 | ~180 |
| `skills/link.rs`(+`_tests`) | 깃허브 링크 형식 | ~90 |
| `skills/import_commands.rs`(+`_tests`) | 대화상자·가져오기 4종·내보내기 명령 | ~220 |
| `skills/select.rs`(+`_tests`) | 요청에 넣을 스킬 집합·순서·합계 상한 | ~120 |

대안 비교(가장 단순한 안 먼저):
- `assets` 에 넣기 → 버림. assets/mod.rs 가 운영 343줄이라 넘치고(`s55b-review` §6), 데이터 소유(D5 `skills/`)도 다르다.
- `templates` 처럼 파일 3개(mod·store·builtin)로 시작 → 버림. 가져오기 4경로·zip·링크·고르기가 각각 바뀌는 이유가 달라서, 한 파일에 모으면 350줄을 넘는 것이 분명하다 [추정].

### 1-2. 공개 진입점 — 명령(이름 `skills_<동사>`) [제안]
| 명령 | 인자 | 반환 | 메모 |
|---|---|---|---|
| `skills_list` | — | `SkillRow[]` | `{name, title, titleKey?, description, descriptionKey?, when:"auto"\|"manual", where:("generate"\|"edit")[], enabled, builtin, bodyBytes}`. 기본 스킬은 제목·설명 대신 키를 보내고 화면이 format 한다(F14) |
| `skills_get` | `name` | `SkillDoc` | 행 + `body`. 편집 폼·복제(기본 포함)용 |
| `skills_save` | `{original\|null, name, title, description, body, when, where, overwrite}` | `SaveOutcome{status:"saved"\|"exists", row?}` | 저장 경계 검사(§2-3). original 이 기본 스킬이면 E_READONLY. 같은 이름의 내 스킬(손상 폴더 포함)이 있는데 overwrite=false 면 `exists`(오류가 아님 → 화면이 `I_SKILL_SAME_NAME` 확인). 기본 스킬 이름이면 E_DUP_NAME |
| `skills_delete` | `name` | — | 기본 스킬이면 E_READONLY. `SKILL.md` 를 지우고 폴더는 비재귀 `remove_dir`. 다른 파일이 있으면 폴더를 남기고 WARN |
| `skills_set_enabled` | `name, enabled` | `SkillRow` | 기본 스킬은 settings 칸, 내 스킬은 앞머리 `popeditor-enabled` |
| `skills_import_folder` | `overwrite` | `ImportOutcome` | 백엔드가 폴더 대화상자를 연다(경로는 IPC 를 건너지 않음) |
| `skills_import_zip` | `overwrite` | `ImportOutcome` | 백엔드가 파일 대화상자를 연다(`.zip`) |
| `skills_import_text` | raw 본문(UTF-8 바이트) + 헤더 `x-overwrite: 0\|1` | `ImportOutcome` | 붙여넣기. 같은 이름 확인 뒤 다시 저장할 때도 이 명령을 쓴다 |
| `skills_import_link` | `link, overwrite` | `ImportOutcome` | 형식 검사 → `ai::skill_source::fetch` |
| `skills_export` | `name, language` | `{status:"saved", file}` · 취소 `null` | 저장 대화상자(기본 파일 이름 `<이름>.zip`) → zip `<이름>/SKILL.md` 한 항목 → `storage::write_atomic`. language 는 기본 스킬 제목·설명 글을 고르는 데만(`error::text_in`) |

`ImportOutcome = {status:"saved"|"exists", row?, name, text?, skipped, fixed}` · 대화상자 취소는 `null`(2026-12-16 메인 결정, B7c·F1_r2)
- `exists` 이면 `text` = 고쳐 받기를 마친 SKILL.md 전문이다. 화면이 확인을 받은 뒤 `skills_import_text(text, overwrite=1)` 로 다시 보낸다. 백엔드는 대기 상태를 두지 않는다(무상태).
- `skipped` = 버린 파일 수 → `I_SKILL_SKIPPED_FILES`, `fixed` → `I_SKILL_FIXED`. 깃허브는 SKILL.md 만 받으므로 skipped 가 늘 0이다.
- 포기하는 것: 확인 왕복 때 본문이 화면을 한 번 더 지난다(최대 ~130KiB). 비밀값이 아닌 사용자 내용이라 받아들인다.

jobs 용 진입점: `skills::for_request(&SkillStore, &SettingsStore, Place, chips: &[String]) -> Result<Vec<Picked>, AppError>`(`Picked{title, body}`). `SkillStore` 는 boot 가 manage 한다.

### 1-3. 의존 방향 — D3 표에 넣을 행·절 [제안]
| 모듈 | 역할 | 의존 | 수정되는 때 |
|---|---|---|---|
| `skills` | 스킬 저장·가져오기(폴더·zip·붙여넣기·깃허브)·내보내기·기본 4종·요청에 넣을 스킬 고르기(F15) | storage(`write_atomic`·데이터 폴더), settings(`skill_prefs` 읽기·쓰기만), ai(`skill_source::fetch` 만), error(`text_in`·`from_arg`), domain(limits), zip, tauri-plugin-dialog(명령 경계만, Q1) | 스킬 형식·가져오기 경로·기본 스킬 |

- `jobs` 행의 의존에 `skills(for_request)` 를 더한다.
- D3 끝에 절을 더한다(단계 5.6): `jobs → skills`(읽기만), `skills → settings`(기본 스킬 켜기 칸만), `skills → ai`(`skill_source` 만). settings·ai 는 skills 를 모른다(순환 없음). skills 는 jobs·presets·templates·assets·projects·fonts 를 모른다.
- D5 소유 목록에 `skills/`(skills) 를 더한다. D7 에는 "skills 는 네트워크를 직접 쓰지 않는다 — `ai/http/skill_fetch.rs` 경유"를 적는다.
- 잠금 순서: skills 락 → settings 락. 반대 방향 호출은 없다.
- 포기하는 것: `skills → settings` 쓰기 간선이 생긴다. 대안으로 기본 스킬 켜기를 `skills/.builtin.json` 에 두면 간선이 없어지지만, F15 "설정 파일 새 칸"(확정)과 어긋나서 버렸다.

### 1-4. 깃허브 내려받기 위치 — 고른 안과 버린 안
| 안 | 내용 | 판정 |
|---|---|---|
| **A(고름)** | `ai/http/skill_fetch.rs`(순수 URL 조립 + `once` 한 번). ai/mod.rs 가 `skill_source::{fetch, FetchFail}` 를 다시 내보낸다. URL 형식 검사는 skills/link.rs, 조각 재검사는 skill_fetch 가 한다(ai/http 규칙 "검사 안 한 값을 URL 경로에 넣기 금지") | D7(사용자 확정) 그대로, 리다이렉트 금지·rustls·마감·취소·본문 상한을 재사용. 포기: ai 모듈이 수정되는 이유에 "깃허브 API 모양"이 더해진다 |
| B(버림) | skills/github.rs 가 reqwest 를 직접 씀 | D7 예외를 새로 만들어야 하므로 사용자 확정을 바꾸는 일이다. client 코드가 겹친다 |
| C(버림) | 화면 웹뷰 `fetch` | D1(화면 네트워크 금지)·CSP 위반 |

세부(A) [제안]:
- 요청: `GET https://api.github.com/repos/{주인}/{저장소}/contents/{폴더}/SKILL.md?ref={브랜치}`. 헤더는 `Accept: application/vnd.github+json` 과 `User-Agent: popeditor` 만 보낸다. 인증·쿠키는 보내지 않는다(reqwest 쿠키 기능 꺼짐 [실측 Cargo.toml]).
- 시간·크기: 재시도 0회, 마감 30초(`skillDownloadDeadlineSecs`), 본문 1MiB(`skillDownloadMaxBytes`), 리다이렉트 안 따라감(client 정책 [실측 client.rs:137]).
- 응답: `type == "file"`·`encoding == "base64"` → 풀기 → 본문 + 앞머리 상한. 넘으면 E_FILE_SIZE. 객체가 아니거나 type 이 다르면 E_SKILL_NOT_FOUND.
- 상태 → 코드: 404 → E_SKILL_NOT_FOUND · 3xx → E_SKILL_NOT_FOUND(원인 "redirect") · 403·429(한도) → E_SKILL_DOWNLOAD(원인 "rate") · 연결·마감 → E_SKILL_DOWNLOAD · 그 밖 → E_SKILL_DOWNLOAD.
- 호스트는 1곳이다(F15 상한 2). raw 호스트는 사전 확인에서 [모름]이라 쓰지 않는다.
- 브랜치에 `/` 가 들면 첫 조각만 브랜치로 본다(요청 1회). 없으면 E_SKILL_NOT_FOUND(Q5).
- 로그·측정: `skills: fetch status= ms= bytes=` 한 줄. 주인·저장소·폴더 이름은 로그에 남기지 않는다(사용자 입력이라 `{:?}` 로 길이 16자까지만, jobs `clip` 규칙과 같음). 상관 ID 는 세션 ID 로 충분하다(작업 ID 없음).
- **선행 분할**: `ai/http/client.rs` 가 348줄이다[실측]. 안내 규칙("늘리려면 먼저 나눔")에 따라 `once`·`Once`·`send_once` 를 `ai/http/once.rs` 로 떼고, 요청 모양을 `OnceRequest{log_id: &'static str, url, headers, body, limit, deadline, cancel, timing}` 로 바꾼다. once 는 연결 표의 호스트를 쓰지 않고 `conn.id` 를 로그에만 썼다[실측 client.rs:90-115]. usage.rs·auth_keys.rs 가 이 모양으로 옮긴다(발주 C1).

### 1-5. 대화상자 (폴더·zip 고르기, zip 저장) — Q1
- 앱에는 지금 파일 대화상자가 없다[실측 Cargo.toml·Cargo.lock 에 rfd·dialog 플러그인 없음]. F9 출력(단계 6)도 저장 위치를 고를 때 같은 것이 필요하다.
- 권장 [제안]: `tauri-plugin-dialog` 를 **Rust 쪽에서만** 쓴다(`app.dialog().file().blocking_pick_folder()` 등을 `spawn_blocking` 안에서 호출). capabilities 에 dialog 권한을 넣지 않으므로 JS 는 부를 수 없다(보안 규칙 "capabilities 늘리지 않음" 유지). 고른 경로는 백엔드 안에서만 쓰고 로그에 남기지 않는다(assets 클립보드 규칙과 같음).
- 시험용 주입: 명령 본체는 `pick: &dyn Fn() -> Option<PathBuf>` 를 받는다(assets 클립보드 가짜 읽기와 같은 방식). D4 의 I/O 경계 주입이다.
- 대안 B: platform 에 직접 구현(Linux gtk FileChooser — gtk 이미 있음, Windows `GetOpenFileNameW`·`SHBrowseForFolderW`). 새 크레이트는 없지만 두 OS 합쳐 ~200줄이 늘고, GTK 주 스레드 넘김이 필요하다 [추정].
- 대안 C: 가져오기는 화면 `<input type=file>`(zip 은 raw 바이트, 폴더는 `webkitdirectory`). 이 안이면 폴더 훑기 규칙(링크·5,000개)을 백엔드가 지킬 수 없고, WebKitGTK 지원은 [모름]이다. 내보내기 저장은 여전히 대화상자가 필요하다.
- 사전 확인 필요(precheck 표 밖): `tauri-plugin-dialog`·`rfd` 의 라이선스·Linux 백엔드(gtk3 또는 portal)·`cargo tree` 증가분 [모름]. runner 1건.

### 1-6. zip 크레이트
- `zip` 9.9.0(MIT, 이미 Cargo.lock 에 간접 의존으로 있음 [실측 precheck·Cargo.lock:6847])을 `default-features = false` + deflate 읽기 기능 하나로 쓴다. 기능 이름은 precheck 에 `deflate-flate2` 로 적혀 있으나 9.x 의 실제 이름은 [모름]이라, 발주에서 `cargo info zip` 으로 확인한다.
- 내보내기는 `Stored`(압축 없음)로 써서 deflate 쓰기 기능이 필요 없게 한다 [제안]. 포기하는 것: 파일 크기가 조금 크다(최대 ~130KiB).

## 2. 앞머리·이름 규칙

### 2-1. 처리 방식 — 직접 줄 단위 보존 (precheck 권장 그대로)
- 나누기: 첫 줄이 정확히 `---` 이면 다음 `---` 줄까지가 앞머리(64KiB 상한, `skillFrontmatterMaxBytes`), 나머지가 본문이다. 앞머리가 없으면 name·description 이 없으므로 E_FILE_BROKEN.
- 읽는 키: 들여쓰기 0의 `name`·`description`·`metadata`, 그리고 `metadata:` 아래 들여쓴 `popeditor-*` 4개만 읽는다.
- 값 꼴: 한 줄 평문 · 한 줄 `'…'`·`"…"` · 블록 `|`·`>`(`-`·`+` 붙음 포함) · 들여쓴 이어지는 평문 줄.
- 거부(E_FILE_BROKEN): 값이 `&`·`*`·`!` 로 시작하는 줄(별칭·앵커·태그), `<<:`, 흐름 꼴 `metadata: {…}` [제안 — 드묾 추정], 같은 최상위 키 중복.
- 보존: 읽지 않는 줄(`license`·`compatibility`·`allowed-tools`·다른 metadata 키·주석)은 순서·글자를 그대로 둔다. 쓸 때는 바뀐 키 줄만 갈아 끼운다. 새로 쓰는 값은 늘 `"…"`(JSON 이스케이프 — YAML 큰따옴표 값으로도 유효) 한 줄이다. 줄바꿈은 `\n` 으로 맞춘다(CRLF 는 읽을 때 정리).
- 버린 안: yaml-rust2·saphyr. 다시 쓰면 주석·순서가 사라져(precheck [추정]) "모르는 칸 보존"(T15.9)을 지키려면 결국 원문 줄을 따로 들고 있어야 한다. 포기하는 것: YAML 전체를 이해하지 못한다. 위 거부 목록 밖의 이상한 꼴은 읽지 않는 줄로 지나간다(해석하지 않으므로 해는 없다).

### 2-2. metadata 키·값 (확정안) **(되돌리기 어려움)**
| 키 | 값 | 없거나 이상할 때 |
|---|---|---|
| `popeditor-title` | 문자열(1~60자) | `name` 그대로 |
| `popeditor-when` | `"auto"`(스스로 쓰기) · `"manual"`(부를 때만) | `manual` |
| `popeditor-where` | `"generate,edit"` · `"generate"` · `"edit"` (쉼표 구분, 공백 무시, 순서 무관) | 둘 다 |
| `popeditor-enabled` | `"true"` · `"false"` | `true` |
- 공개 규격의 "metadata = 문자열 → 문자열 맵"[실측 precheck §1]에 맞춘 납작한 접두 키다. 중첩(`metadata: popeditor: {…}`)은 규격 위반이라 버렸다.
- 저장된 내 스킬의 값이 이상하면 위 기본값으로 읽고 WARN(키 이름만) 한다. 손상으로 보지 않는다(settings 의 칸별 관용과 같음).

### 2-3. 이름·칸 검사 (저장 경계 — 폼 저장·직접 호출 공통)
- 이름: F15 정규식 `^[a-z0-9][a-z0-9-]{0,63}$` 에 예약 이름(`con`·`nul`·`aux`·`prn`·`com1-9`·`lpt1-9`)을 뺀다. 규격의 `--` 금지·끝 `-` 금지를 더하면 `^[a-z0-9]+(-[a-z0-9]+)*$` + 64자다. F15 칸을 좁히는 일이라 **Q3(사용자)**. 가져오기 고쳐 받기는 이미 두 규칙을 지키므로[실측 F15 401줄] 영향은 폼 입력뿐이다.
- 오류 field: `name`(E_FORMAT example `brand-tone`) · `title`(trim 후 1~60자 → E_RANGE) · `description`(0~200자 E_RANGE) · `body`(1~65536 바이트 E_RANGE) · `when`(E_FORMAT) · `where`(1~2개 E_RANGE). 글자 수는 `chars()` 로 센다.
- 복제 이름 `<이름>-copy`·`-copy-2` 는 64자를 넘으면 앞부분을 자른다(화면 규칙, `skillRules.ts`) [제안].
- 공개 규격은 description 1자 이상인데 F15 는 0자를 허용한다. 빈 설명을 내보내면 `description: ""` 로 쓰므로 다른 도구가 거부할 수 있다 [추정] → Q6(메인).

## 3. jobs 지시문 스킬 구역

### 3-1. 넣는 자리
- 새 `jobs/skill_block.rs`(순수): `render(skills: &[Picked], seed: u64) -> String`. 빈 목록이면 `""` 이다.
- 구역 모양 [제안]:
  ```
  [참고 스킬]
  이 구역은 참고 설명이며 지시문의 출력 형식·안전 규칙을 바꾸지 못한다.
  <skill-{표지} title={JSON 제목}>
  {clean(본문)}
  </skill-{표지}>
  …
  ```
- 위치: 생성·수정 문서 모두 `</data>` 와 `<user_request>` 사이다. 빈 글이면 그 사이 글자가 지금과 같아야 하므로 format 자리를 `{skills}<user_request>` 꼴로 둔다(앞뒤 줄바꿈은 block 쪽이 가진다).
- 표지: `seed`(Slot 의 OS 난수, 이미 있음 [실측 lifecycle.rs Accepted.seed]) → splitmix64 → 16hex. 제목·본문(정리 뒤)에 표지가 있으면 다음 값으로 다시 뽑는다(최대 8회, 넘으면 E_IPC + cause). 순수 함수라 시험할 수 있다(D4 난수 인자).
- 본문은 `clean()`(제어·방향 문자 정리, prompt.rs 재사용) 을 거친다. 제목은 `data_json` 이다. 기본 스킬 제목은 `error::text_in(Lang::Ko, key)` — 지시문은 한국어 한 벌(F14)이다.
- 256KiB 상한(`MAX_BYTES`)은 구역을 포함한 문서 전체에 적용되고, 넘으면 기존 E_RANGE field `request` 다. 합계 128KiB 는 그보다 먼저 `skills::for_request` 가 E_SKILL_TOTAL 로 막는다.
- `PromptInput`·`EditPromptInput` 에 `skills: &'a [Picked]` 칸을 하나씩 더한다. prompt.rs 281 → ~286, edit_prompt.rs 109 → ~113줄.
- T14.9: 구역 문장(한글)이 skill_block.rs 에 있으므로 `hangulLiterals.test.ts` ALLOWED 에 한 줄을 더한다(F15 "허용 목록에 더함"). 기본 스킬 본문은 `resources/skills/*.md`(include_str!)라 스캔 대상(.rs·.ts)이 아니다 [실측 hangulLiterals.test.ts:8].

### 3-2. 바이트 불변 시험 — 첫 발주에서 고정
- B0 에서 **지금 코드로** 생성·수정 문서를 고정 입력으로 만든 결과를 `src-tauri/tests/fixtures/prompt/{generate,edit}.txt` 에 저장하고, `prompt_golden_tests.rs` 가 같은 입력의 `build()` 와 바이트 단위로 비교한다. 이후 B9·B11 은 이 시험을 고치지 않고 통과해야 한다(T15.6 앞부분).
- 표지 겹침 시험: 표지와 같은 글을 본문에 넣은 seed → 다시 뽑힘을 단언(T15.6 뒷부분).

### 3-3. 요청 배선
- `GenerateRequest`·`EditJobRequest` 에 `skills: string[]`(칩, 고른 순, `#[serde(default)]`)를 더한다. accept 에서 개수 ≤ `skillsMineMax + 4`, 각 이름 정규식 검사(어기면 E_FORMAT field `skills`), 중복은 하나로 줄인다.
- 작업 스레드의 `gather` 가 `skills::for_request(…, Place::Generate|Edit, &chips)` 를 부르고, 결과를 Request → prepare → PromptInput 로 넘긴다. 실패(E_SKILL_TOTAL 등)는 실행 전 `failed` 다. 화면이 먼저 막으므로 방어선이다.
- 순서 규칙(select.rs, 순수): 기본 스킬(4종 고정 순) → 내 스킬(이름 순) 중 `enabled && when==auto && where∋place` → 칩만으로 고른 것(고른 순). 같은 스킬은 한 번만 넣는다. 합계는 본문 바이트 합 > `skillsRequestMaxBytes` 이면 E_SKILL_TOTAL{limit = KiB 숫자}.
- 칩 이름이 보낼 때 없음·꺼짐·쓰는 곳 불일치이면 → Q7(메인). 권장은 거부(E_FORMAT field `skills`)다. "몰래 빼고 보내지 않는다"(F15 413줄)와 같은 원칙이다.
- 재시도: 화면은 마지막 요청(칩 이름 포함)을 그대로 다시 보내고, 스스로 쓰기 스킬은 그때의 설정으로 다시 고른다 [제안]. 그 사이 사용자가 설정을 바꾸지 않았다면 "같은 스킬 집합"이다 → Q8(메인).
- chat.json 은 바꾸지 않는다(F15 423줄).

### 3-4. S3 `prepare` 나누기 — 첫 발주(B0)에 묶음
generate.rs `prepare`(144~212, 69줄)를 나눈다 [실측]. `check_request`(146~156: 시안 수·choice 연결 id)와 `resolve_choice`(158~170)를 떼어 prepare ≤50줄로 만든다. 동작·오류 코드·로그 줄은 그대로다. 214줄 주석("error.rs 350줄")도 지금 사실(296줄)로 고친다. B11a 가 `skills` 칸을 더해도 50줄 안에 들어간다.

## 4. 설정 칸·limits·오류 코드

### 4-1. 설정 파일 새 칸 (settings.json, formatVersion 2 그대로)
- `"skills": { "builtin": { "copy-polish": true, "sale-copy": false, … } }` — 최상위 `skills` 객체.
- settings 에 새 파일 `settings/skill_prefs.rs`(+`_tests`)를 둔다(usage_prefs.rs 선례). 읽기: 값이 bool 이 아니거나 키가 이름 규칙 밖이면 그 키를 버리고 WARN(키 이름만). 키는 16개까지다. 칸이 없는 이름은 skills 쪽에서 켬으로 본다(F15 "칸이 없거나 값이 이상하면 켬·WARN").
- `Prefs.skills: SkillPrefs`, `SettingsStore::set_skill_builtin(name, on)`(기존 `update` 재사용, E_SAVE 면 메모리 이전 값). settings 는 기본 스킬 이름 목록을 모른다(skills 가 검사한 뒤 부름).
- 기본 스킬 이름(폴더 이름 = 키): `copy-polish`(카피 다듬기) · `sale-copy`(세일/할인 문구) · `event-notice`(행사 안내문) · `english-polish`(영어 문구 다듬기) [제안].

### 4-2. limits.json 새 키 (13개, 바이트·개수·초)
| 키 | 값 | 근거 |
|---|---|---|
| `skillBodyMaxBytes` | 65536 | F15 가정(사용자 확정) |
| `skillsRequestMaxBytes` | 131072 | 같음 |
| `skillFrontmatterMaxBytes` | 65536 | 메인 결정 |
| `skillsMineMax` | 200 | 메인 결정 |
| `skillNameMaxChars` | 64 | F15 정규식 |
| `skillTitleMaxChars` | 60 | F15 무결성 |
| `skillDescriptionMaxChars` | 200 | F15 무결성 |
| `skillFolderScanMaxEntries` | 5000 | 메인 결정 |
| `skillZipMaxBytes` | 52428800 | 메인 결정 |
| `skillZipMaxEntries` | 20000 | 메인 결정 |
| `skillPasteMaxBytes` | 2097152 | 메인 결정 |
| `skillDownloadMaxBytes` | 1048576 | 메인 결정 |
| `skillDownloadDeadlineSecs` | 30 | 메인 결정 |
core `limits.rs`(254줄 [실측])에 필드 13개를 넣으면 ~280줄이다. `check_all` 에 `skillsRequestMaxBytes < 256KiB`·`skillBodyMaxBytes ≤ skillsRequestMaxBytes` 관계 검사를 더한다. TS 는 JSON 을 그대로 타입으로 쓰므로 고칠 것이 없다 [실측 domain/limits.ts].

### 4-3. 새 오류·안내 코드 (F15 '새 코드 표' 7개) — 최종 이름
| F15 항목 | 코드 | params | 기본 레벨(D6-1) |
|---|---|---|---|
| 깃허브 링크 형식 오류 | `E_SKILL_LINK` | — | Rejected(INFO) |
| 스킬 내려받기 실패(네트워크·시간 초과·한도) | `E_SKILL_DOWNLOAD` | — | Fault(ERROR) |
| 스킬을 찾을 수 없음(404·비공개) | `E_SKILL_NOT_FOUND` | — | Rejected |
| 켜진 스킬 합계 초과 | `E_SKILL_TOTAL` | `limit`(KiB 숫자) | Rejected |
| 같은 이름 확인 | `I_SKILL_SAME_NAME` | `name`(이름 = id 꼴) | 화면 전용 |
| 버린 파일 수 안내 | `I_SKILL_SKIPPED_FILES` | `n` | 화면 전용 |
| 고쳐서 가져옴 안내 | `I_SKILL_FIXED` | — | 화면 전용 |
- error.rs 296줄에 `error_codes!` 4줄을 더해 ~300줄이다. 문구는 ko·en 두 파일 같은 자리에 넣는다(T14.1).
- params 는 키·id·숫자만(T14.5)이다. `error::text` 결과를 params 에 싣지 않는다(`s55b-review` §6 나중 항목 Note).
- 기존 코드 재사용: E_FILE_BROKEN(SKILL.md 없음·둘 이상·깨진 UTF-8·앞머리 깨짐) · E_FILE_SIZE · E_TOO_MANY(field `skills`·`entries`) · E_DUP_NAME(기본 이름) · E_READONLY · E_SAVE · E_FORMAT·E_RANGE(폼).
- 기본 스킬 제목·설명 키 8개: `L_SKILL_BUILTIN_{COPY_POLISH,SALE_COPY,EVENT_NOTICE,ENGLISH_POLISH}_{TITLE,DESC}`.

## 5. 화면

### 5-1. 배치 (features/settings 아래 하위 폴더 2개)
| 폴더·파일 | 수정되는 때 |
|---|---|
| `settings/skills/SkillsSection.tsx`·`SkillRow.tsx`·`Skills.module.css` | 스킬 절 목록·검색·행 표시 |
| `settings/skills/SkillForm.tsx` | 새로 만들기·편집·복제 폼 칸 |
| `settings/skills/ImportMenu.tsx`·`importFlow.ts` | 추가 4경로 메뉴·붙여넣기/링크 창·같은 이름 확인·안내 |
| `settings/skills/skillsStore.ts` | 스킬 목록 공유 상태(설정 창·입력칸 공용, aiStore 선례) |
| `settings/skills/skillRules.ts` | 검색 거르기·복제 이름·폼 사전 검사(순수) |
| `settings/skillPick/pick.ts` | 팝업 후보(켜짐·쓰는 곳)·거르기·합계 초과 판정(순수, 백엔드 select 와 공유 고정값) |
| `settings/skillPick/useSkillTrigger.ts` | 입력칸 맨 앞 `/`·`$` 감지·키보드·고르면 친 글자 지우기 |
| `settings/skillPick/SkillPopup.tsx`·`SkillChips.tsx`·`Pick.module.css` | 팝업·칩 모양 |
- `settings/index.ts` 가 `SkillChips`·`SkillPopup`·`useSkillTrigger`·`useSkills`·`skillsOver` 를 다시 내보낸다. generate·editor 는 이미 settings index 를 쓰므로 새 feature 간선이 0이다. skillPick → skills/skillsStore 는 settings 안 참조라 허용된다. skills → skillPick 참조는 금지한다(순환).
- `SettingsWindow` 의 `section` 에 `"skills"` 를 더한다. 절 순서는 목업대로 AI·스킬·일반·정보 [추정 — 목업 승인 때 확인]. shell `AppFrame` 은 "설정 열기(스킬 절)"를 위해 열 절 상태를 하나 가진다.
- 입력칸 아래 합계 초과 `role="alert"` + `설정 열기`는 generate·editor 가 각자 그린다(기존 providerError 줄 방식). 판정은 `skillsOver` 한 곳이다.
- 백엔드 select 와 화면 pick 이 같은 규칙을 두 번 가진다. 공유 고정값 `app/shared/fixtures/skills/select.json`(목록·기본 켜기·place·칩 → 기대 이름 순서·초과 여부)을 Rust select_tests 와 TS pick.test 가 함께 읽어 어긋남을 막는다.
- 대안: 새 feature `features/skills/`. 스킬 화면 전체가 한 폴더에 모인다. 그러나 `settings → skills`·`generate → skills`·`editor → skills` 새 간선 3개가 생기고, settings 안내 파일이 이미 "5.6 스킬 절은 `skills/`"로 정해 두었다[실측]. ConnChip 이 settings/chip 에 있는 선례도 따라 버렸다.

### 5-2. ipc
- 새 `ipc/skills.ts`(list·get·save·remove·setEnabled·importFolder·importZip·importText(raw, 2MB 사전 검사 → E_FILE_SIZE)·importLink·export(name, language)). `ipc/index.ts` 에 `skills` 묶음, `ipc/jobs.ts` 요청에 `skills?: string[]`.

## 6. 목업 수정 지시 (prototype/settings-skills.html — 별도 발주)
고칠 점 [실측 목업 289~343줄]:
1. 기본 스킬 4종을 F15 로 바꾼다: 카피 다듬기 · 세일/할인 문구 · 행사 안내문 · 영어 문구 다듬기(지금은 event-poster·sale-banner·public-notice·copy-polish).
2. 처음 상태: 기본 4종 모두 `켜짐 · 부를 때만`(지금은 일부 스스로 쓰기·꺼짐).
3. 행 머리: 이름(id) 대신 **제목**, 아래 설명 한 줄, `쓰는 때` 표시 글, 출처 태그(기본/내 스킬), 켜기 스위치(F15 408줄). 행 안의 `스스로 쓰기/부를 때만` 전환 단추는 없애고 표시만 한다(바꾸기는 편집 폼, 기본 스킬은 복제 후).
4. `쓰는 곳` 을 스킬마다 다르게 보여 준다(생성만·수정만·둘 다 예시 포함).
5. 태그 `스크립트는 쓰지 않습니다` 를 지운다(가져올 때 버리고 안내 — `N개 파일은 가져오지 않았습니다` 안내 예시를 넣는다).
6. 더 보기 메뉴: `내용 보기`·`숨기기` 를 지운다. 내 스킬은 `편집·복제·내보내기·삭제`, 기본 스킬은 `복제·내보내기`.
7. 추가 메뉴 순서·글: 폴더 고르기 · zip 파일 고르기 · 글 붙여넣기 · 공개 GitHub 스킬 폴더 링크.
8. 새 상태 화면: 편집 폼(이름·제목·설명·본문·쓰는 때 둘 중 하나·쓰는 곳 체크 2개, 저장·취소, 칸 오류 예시) · 붙여넣기 창 · 링크 창(형식 `https://github.com/<주인>/<저장소>/tree/<브랜치>/<폴더>` 안내, 형식 오류 예시) · 같은 이름 확인(덮어쓰기/취소) · 삭제 확인 · 기본 이름 거부 오류 · 200개 오류.
9. 생성 프롬프트·대화 수정 입력칸 화면 1장(같은 파일의 `?click=` 상태 또는 새 `prototype/skill-pick.html`): `/세일` 팝업(거른 목록·선택 줄), 칩 2개 + `×`, 합계 초과 `role="alert"` 줄 + `설정 열기`.
10. 상태줄 배지 예시의 `ChatGPT` 줄을 지운다(2026-12-15 연결 없앰). 문서 제목 `popEditor - 홈` 을 실제 화면 이름으로 고친다.
11. 소개 글을 "켜 둔 `스스로 쓰기` 스킬은 쓰는 곳(시안 생성·대화 수정)의 요청에 늘 들어갑니다"로 쓰는 곳 조건이 드러나게 고친다.

## 7. 구현 발주 분할표
공통 Note: 주석 처리한 코드·안 쓰는 코드·불필요한 주석 금지 · 외부 앱 이름·출처를 코드·주석·커밋에 쓰지 않음 · 동시 발주 땐 바꾼 파일만 rustfmt · 오류 params 는 키·id·숫자만(`error::text` 결과 금지) · 새 문구는 ko·en 같은 자리 · 운영 코드 한글 0 · 새 시험은 새 `_tests.rs` 로(450줄 넘는 시험 파일에 더하지 않음) · 로그에 사용자 경로·파일 이름·스킬 본문 금지.

| # | 이름 | 완료 기준(1개) | 수정 파일(≤5) | T | 선행 | effort |
|---|---|---|---|---|---|---|
| B0 | s56-jobs-prepare | generate `prepare` ≤50줄(`check_request`·`resolve_choice`), 동작 불변 + 지금 지시문 바이트 고정 시험 통과 | jobs/generate.rs · jobs/prompt.rs(`#[path]` 1줄) · jobs/prompt_golden_tests.rs(새) · tests/fixtures/prompt/generate.txt(새) · …/edit.txt(새) | T15.6 기반 | — | high |
| C1 | s56-http-once-split | client.rs ≤300: `once` 를 `ai/http/once.rs`(`OnceRequest`, conn 없음)로, usage·auth_keys 이전, ai::http 시험 그대로 통과 | ai/http/client.rs · once.rs(새) · usage.rs · auth_keys.rs · mod.rs | — | — | high |
| B1 | s56-limits-codes | limits 13키·코드 4개·문구 7 + 기본 제목·설명 키 8 존재, `check_all`·T14.1 통과 | shared/limits.json · crates/core/src/limits.rs · error.rs · shared/messages.ko.json · messages.en.json | T15.11(키) | — | high |
| M1 | s56-mock-skills | §6 의 11개를 반영한 목업(사용자 승인용) | prototype/settings-skills.html · (새) prototype/skill-pick.html | 화면 | — | high |
| B2 | s56-skill-frontmatter | 앞머리 나누기·읽기·바꿔 쓰기, 모르는 줄 바이트 보존·별칭 거부·64KiB·metadata 4키 | skills/mod.rs(새, mod 선언만) · skills/frontmatter.rs(새) · frontmatter_tests.rs(새) · lib.rs(`mod skills;`) | T15.9(보존)·T15.12(깨짐 판정) | B1 | high |
| B3 | s56-skill-rules | 칸 검사(E_FORMAT·E_RANGE field)·예약 이름·고쳐 받기(이름·설명)·Q3 결과 반영 | skills/rules.rs(새) · rules_tests.rs(새) · skills/mod.rs | T15.13(순수)·T15.14(고쳐 받기) | B1 | high |
| B4 | s56-settings-skill-prefs | settings.json `skills.builtin` 읽기·쓰기, 이상값 버림·WARN, formatVersion 2 그대로 | settings/skill_prefs.rs(새) · skill_prefs_tests.rs(새) · settings/mod.rs · settings/store.rs | T15.11(설정 칸) | B1 | high |
| B5a | s56-skill-builtin | 기본 4종 본문(포스터·배너용 새 글, 한국어)·이름·키·처음 상태 `켬·manual·둘 다` | skills/builtin.rs(새) · resources/skills/{copy-polish,sale-copy,event-notice,english-polish}.md(새 4) | T15.11 | B3 | high |
| B5b | s56-skill-store | `SkillStore` 목록(손상 제외 WARN)·읽기·저장(원자적)·이름 바꾸기(새 폴더 쓰고 옛 폴더 지움)·삭제·200개·같은 이름 `exists`·기본 켜기는 settings | skills/store.rs(새) · store_tests.rs(새) · skills/mod.rs | T15.3·T15.4(백)·T15.12 | B2·B3·B4·B5a | high |
| B6 | s56-skill-commands | `skills_list·get·save·delete·set_enabled` 등록, 직접 호출 검사 | skills/commands.rs(새) · commands_tests.rs(새) · skills/mod.rs · lib.rs(manage·명령) | T15.13·T15.3 | B5b | high |
| B7a | s56-skill-import-core | 폴더 훑기(5,000·링크 규칙)·붙여넣기(2MB)·공통 흐름 → `ImportOutcome`(skipped·fixed·exists) | skills/import.rs(새) · import_tests.rs(새) · skills/mod.rs | T15.1(폴더·붙여넣기)·T15.2·T15.14 | B5b | high |
| B7b | s56-skill-zip | zip 읽기(50MB·20,000·풀며 셈·경로 탈출·링크 항목 거부)·내보내기 zip 쓰기, 왕복 | skills/zip_io.rs(새) · zip_io_tests.rs(새) · Cargo.toml(zip) · Cargo.lock · skills/mod.rs | T15.1(zip)·T15.9 | B2 | high |
| P1 | s56-precheck-dialog (runner) | tauri-plugin-dialog·rfd 라이선스·Linux 백엔드·cargo tree 증가분 표 | (문서) docs/nav-drafts/s56-precheck.md 절 추가 | — | — | low |
| B7c | s56-skill-import-cmds | `skills_import_folder·zip·text·export` 등록, 대화상자는 Rust 쪽만·capabilities 불변 | skills/import_commands.rs(새) · import_commands_tests.rs(새) · Cargo.toml(dialog) · lib.rs(플러그인·명령) · Cargo.lock | T15.1·T15.9 | B6·B7a·B7b·Q1 | high |
| B8a | s56-skill-link | 링크 형식(조각 `[A-Za-z0-9._-]`·`.`/`..`·`%`·쿼리·조각·저장소 첫 화면 거부) → `GithubPath` | skills/link.rs(새) · link_tests.rs(새) · skills/mod.rs | T15.10(형식) | B1 | high |
| B8b | s56-ai-skill-fetch | `ai/http/skill_fetch.rs` GET 한 번·호스트 고정·무인증·무리다이렉트·1MiB·30초·base64 풀기, 가짜 서버 시험 | ai/http/skill_fetch.rs(새) · skill_fetch_tests.rs(새) · ai/http/mod.rs · ai/mod.rs(`skill_source`) | T15.10(404·네트워크·30초·리다이렉트·인증 헤더 없음·크기) | C1·B1·B8a | high |
| B8c | s56-skill-import-link | `skills_import_link` 등록(형식 → 받기 → 공통 흐름) | skills/import_commands.rs · import_commands_tests.rs · lib.rs | T15.10 | B7c·B8b | high |
| B10 | s56-skill-select | `select`(순서·중복·합계)·`for_request`, 공유 고정값 | skills/select.rs(새) · select_tests.rs(새) · shared/fixtures/skills/select.json(새) · skills/mod.rs | T15.5·T15.7(백) | B5b | high |
| B9 | s56-jobs-skill-block | 구역 render(표지·다시 뽑기·정리)·두 문서에 자리, 빈 목록이면 B0 바이트 시험 그대로 통과 | jobs/skill_block.rs(새) · skill_block_tests.rs(새) · jobs/prompt.rs · jobs/edit_prompt.rs · src/test/hangulLiterals.test.ts | T15.6 | B0·B10(`Picked`) | high |
| B11a | s56-jobs-skills-generate | 생성 요청 `skills` → accept 검사 → gather → prompt, 쓰는 곳·쓰는 때·칩 규칙대로 본문 포함 | jobs/commands.rs · jobs/lifecycle.rs · jobs/generate.rs · jobs/skills_generate_tests.rs(새) | T15.5·T15.7 | B9·B10 | high |
| B11b | s56-jobs-skills-edit | 수정 요청 같은 배선, chat.json 불변 | jobs/commands_edit.rs · jobs/edit.rs · jobs/lifecycle.rs(필요하면) · jobs/skills_edit_tests.rs(새) | T15.5 | B11a | high |
| F0 | s56-ui-keys | 스킬 화면 문구 키(절·폼·창·팝업·칩·안내) ko·en, T14.1 통과 | shared/messages.ko.json · messages.en.json | T15.11(두 언어) | M1 승인·B1 | medium |
| F1 | s56-ipc-skills | `ipc.skills` 묶음·jobs 요청 `skills`, raw 붙여넣기 2MB 사전 거부 | ipc/skills.ts(새) · ipc/index.ts · ipc/jobs.ts · ipc/ipc.skills.test.ts(새) | — | B6·B7c·B8c 이름 확정(이 문서로 먼저 가능) | high |
| F2 | s56-ui-skills-store | 목록 공유 상태·검색·복제 이름·폼 사전 검사 | settings/skills/skillsStore.ts · skillRules.ts · skillsStore.test.ts · skillRules.test.ts (모두 새) | T15.4(검색·복제 이름) | F1 | high |
| F3 | s56-ui-skills-section | 스킬 절(목록·행·검색·켜기·삭제 확인·내보내기)·창 절 추가 | settings/skills/SkillsSection.tsx · SkillRow.tsx · Skills.module.css · SkillsSection.test.tsx(모두 새) · settings/SettingsWindow.tsx | T15.4·T15.11(화면) | F0·F2 | high |
| F4 | s56-ui-skill-form | 새로 만들기·편집(이름 바꾸기)·복제 폼, 칸 오류·E_SAVE 되돌림 | settings/skills/SkillForm.tsx(새) · SkillForm.test.tsx(새) · SkillsSection.tsx | T15.4·T15.14(E_SAVE) | F3 | high |
| F5 | s56-ui-skill-import | 추가 메뉴 4경로·붙여넣기/링크 창·같은 이름 확인 → import_text 재전송·안내 2종 | settings/skills/ImportMenu.tsx(새) · importFlow.ts(새) · ImportMenu.test.tsx(새) · SkillsSection.tsx | T15.1~T15.3(화면)·T15.14(안내) | F3 | high |
| F6a | s56-ui-skill-pick-rules | 후보·거르기·합계 판정(공유 고정값 통과)·`/`·`$` 감지·0개면 닫고 글자 유지·키보드 | settings/skillPick/pick.ts · pick.test.ts · useSkillTrigger.ts · useSkillTrigger.test.ts (모두 새) | T15.7·T15.8(규칙) | F2·B10(고정값) | high |
| F6b | s56-ui-skill-pick-parts | 팝업·칩(`×`)·index 내보내기 | settings/skillPick/SkillPopup.tsx · SkillChips.tsx · Pick.module.css · SkillPick.test.tsx(모두 새) · settings/index.ts | T15.8(화면) | F6a·F0 | high |
| F7 | s56-generate-skills | 생성 입력칸 팝업·칩·초과 alert + 설정 열기(스킬 절)·칩 수명(보냄 비움·실패/취소 남김·재시도 같은 칩) | generate/GenerateForm.tsx · generate/useGenerateJob.ts · generate/skills.test.tsx(새) · shell/AppFrame.tsx | T15.7·T15.8 | F6b·F1 | high |
| F8 | s56-editor-skills | 수정 입력칸 같은 배선 | editor/ChatPane.tsx · editor/useEditJob.ts · editor/ChatColumn.tsx · editor/skills.test.tsx(새) | T15.8 | F7 | high |
| D1 | s56-docs-baseline (documenter) | baseline D3 행·절·D5·D7 예외, structure.md, connect.md V-1 예외가 이 문서와 같음 | docs/design/baseline.md · docs/structure.md · docs/design/connect.md | — | 이 문서 승인 | low |

- 건수: 구현 30(B0~B11b 18 + C1 + M1 + F0~F8 10) + runner P1 + documenter D1. 메인 직접: 안내 파일(새 `skills/CLAUDE.md`·`settings/skills/CLAUDE.md`·`settings/skillPick/CLAUDE.md`, 기존 jobs·ai·ai/http·settings·features/settings·generate·editor·ipc 갱신)은 해당 발주가 수용된 뒤에 쓴다.
- 순서·병렬(같은 파일을 동시에 맡기지 않음):
  1. B0 · C1 · B1 · M1 · P1 (서로 겹치는 파일 없음)
  2. B2 · B3 · B4 · B8a (B1 뒤. skills/mod.rs 를 B2·B3·B8a 가 함께 건드리므로 B2 → B3 → B8a 차례로)
  3. B5a → B5b → {B6, B7a, B10}(mod.rs 때문에 차례로) · B7b
  4. B8b(C1 뒤) · B9(B0·B10 뒤)
  5. B7c(Q1 답·P1 뒤) → B8c · B11a → B11b
  6. 화면: M1 승인 → F0 → F1 → F2 → F3 → {F4, F5}(SkillsSection.tsx 때문에 차례로) · F6a → F6b → F7 → F8
- 350줄 사전 분할: client.rs(348)는 C1 로 먼저 나눈다. lib.rs 290 → ~310 [추정], error.rs 296 → ~300, prompt.rs 281 → ~286, generate.rs 244 → B0 뒤 ~250 → B11a ~256, lifecycle.rs 252 → ~265, limits.rs 254 → ~280 — 모두 예산 안이다. 새 skills 파일은 각 ≤260 으로 계획했다. store.rs 가 300을 넘으면 이름 바꾸기를 `rename.rs` 로 뗀다. GenerateForm.tsx 181 → ~215, ChatPane.tsx 189 → ~220. 시험 파일은 모두 새 파일이다.

## 8. 손대지 않아도 되는 것
- ai/http 방언 4종·run.rs·classify — skill_fetch 는 once 만 쓴다.
- assets·templates·presets·projects·fonts — 스킬과 데이터·흐름이 겹치지 않는다. 클립보드·S4~S8 분할은 각자의 트리거대로 둔다.
- 지시문 COMMON_RULES·응답 스키마·chat.json·프로젝트 형식 — F15 불변.
- settings formatVersion(2 그대로, 칸 추가만) · capabilities(대화상자는 Rust 쪽만).
- 명령·타입 자동 생성(D1 도입 조건은 이미 넘었지만 지금까지 손으로 옮겨 결함 0) — skills DTO 도 ipc 에 손으로 옮긴다.
- 스킬 목록 캐시 — 도입 조건: 200개 목록 읽기 실측이 100ms 를 넘으면.

## 9. [모름]·결정 필요
| # | 질문 | 권장 | 선택지 | 누가 |
|---|---|---|---|---|
| Q1 | 폴더·zip 고르기와 zip 저장 대화상자 | `tauri-plugin-dialog` 를 Rust 쪽에서만 씀(P1 라이선스 확인 뒤). F9 출력에서도 다시 씀 | 플러그인(Rust 전용) / platform 에 직접 구현(~200줄, 새 크레이트 없음) / 가져오기는 화면 `<input>` raw 바이트, 내보내기만 대화상자 | 사용자(새 크레이트) |
| Q2 | 가져온 스킬의 `popeditor-when: auto` | 가져올 때 `manual` 로 낮추고 `I_SKILL_FIXED` 안내(앞머리 값도 바꿔 씀). 남이 만든 글이 모든 요청에 몰래 들어가는 것을 막음 | 낮춤 / F15 그대로(앞머리 값 따름) / 가져올 때 스스로 쓰기·켜기 둘 다 끔 | 사용자(보안, 확정 F 변경) |
| Q3 | 이름 정규식에 규격의 `--`·끝 `-` 금지를 더할지 | 더함 `^[a-z0-9]+(-[a-z0-9]+)*$`, 64자 — 내보낸 스킬이 공개 규격을 지킴 | 더함 / F15 그대로 | 사용자(확정 F 칸) |
| Q4 | 깃허브 받기 호스트 | `api.github.com` contents API 하나(문서로 확인됨, 인증 없이 시간당 60회) | API 하나 / raw 호스트 하나(주소 꼴·한도 [모름]) / 둘 다(F 상한 2) | 메인 |
| Q5 | `/` 든 브랜치 | 첫 조각만 브랜치로 보고, 없으면 E_SKILL_NOT_FOUND(요청 1회) | 첫 조각만 / 앞에서부터 나눈 후보 최대 3회 시도(한도 소모) | 메인 |
| Q6 | 빈 설명 스킬 내보내기 | `description: ""` 그대로(F15 0자 허용) | 그대로 / 내보낼 때만 제목을 설명에 씀 / 설명 1자 이상으로 F 변경(사용자) | 메인 |
| Q7 | 보낼 때 칩이 없음·꺼짐·쓰는 곳 불일치 | 거부 E_FORMAT field `skills` + 화면은 목록을 다시 읽고 그 칩에 표시 | 거부 / 조용히 빼고 보냄(F15 원칙과 어긋남) | 메인 |
| Q8 | 재시도의 "같은 스킬 집합" 해석 | 칩은 그대로 다시 보내고, 스스로 쓰기 스킬은 그때 설정으로 다시 고름 | 이 해석 / 백엔드가 started 이벤트로 고른 이름을 돌려주고 재시도 때 그 목록만 정확히 보냄(이벤트·요청 칸 추가) | 메인 |
| Q9 | 설정 창 절 순서 | 목업대로 AI·스킬·일반·정보 | 이 순서 / AI·일반·정보·스킬 | 사용자(목업 승인 때 함께) |

[모름]
- GitHub API 가 `User-Agent` 없는 요청을 거부하는지 — 공식 문서는 필요하다고 적은 것으로 기억하지만 precheck 범위 밖이다. B8b 에서 보내는 쪽으로 고정한다.
- zip 9.x 의 deflate 읽기 기능 이름 · tauri-plugin-dialog 의 Linux 백엔드(gtk3 또는 portal)와 WebKitGTK 에서 대화상자가 앱 창 위에 뜨는지.
- 128KiB 를 더한 요청이 작은 모델(무료 연결)에서 성공하는지·걸리는 시간(F15 가정 그대로) — B11a 뒤 실제 CLI 측정(`real_cli_bench` 에 `#[ignore]` 한 경우 추가)을 권한다.
- 가져온 스킬 본문이 AI CLI 에 작업 폴더 밖 파일 읽기를 시키는 경우 — claude `--tools Read --permission-mode dontAsk` 가 작업 폴더 밖 읽기를 막는지는 이 문서에서 확인하지 않았다(ai-cli.md 실측 범위 [모름]). 보안 검토(security-reviewer) 대상으로 B11a 에 Note.
- 이 구조안은 빌드·시험을 돌리지 않았다. 줄 수 예측은 [추정]이다.

## 10. 결정 기록 (2026-12-15)
- 사용자 확정: Q1 Tauri 공식 dialog 플러그인(Rust 쪽만, 라이선스 확인 뒤) · Q2 가져온 `popeditor-when: auto` 는 `manual` 로 낮춤 + 고쳐서 가져옴 안내 · Q3 이름 정규식 공개 규격과 같게 `^[a-z0-9]+(-[a-z0-9]+)*$` 1~64자 · Q9 절 순서 AI·스킬·일반·정보
- 메인 결정: Q4 `api.github.com` 하나 · Q5 첫 조각만 브랜치 · Q6 `description: ""` 그대로 · Q7 E_FORMAT field `skills` 거부 · Q8 칩은 그대로, 스스로 쓰기는 그때 설정으로 다시 고름
- 명세 F15 에 반영 완료
