# app/src-tauri/src/jobs — AI 작업 조율 (F5·F6·F7)
역할: 시안 생성·대화 수정 흐름(제공자 결정·템플릿 배정·스킬 고르기·프롬프트·실행·정규화·재요청·진행 이벤트·취소)이 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§3~§5 · s5-structure.md · s55-p6b-split.md · s55-chatgpt-removal.md · s55b-structure.md(F14 params 키화) · s56-structure.md §3·§9(F15 스킬 구역·보안) · s56-review.md §5 · s8-structure.md(F22 자동 없앰) · docs/design/baseline.md D3·D4·D6-1 · docs/design/ai-cli.md · docs/design/design-format.md F5·F7 · docs/design/connect.md V-1·V-8 · 명세 F5·F6·F7·F12·F13·F14·F15·v020.md F22

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `jobs_generate(request, onEvent)`·`jobs_edit(request, onEvent)`(작업 ID 16hex, Channel 이벤트, 요청 `skills?: string[]` 칩 이름 — 없으면 빈 배열)·`jobs_cancel` · `JobStore`(boot manage, 동시 1개, 2번째는 E_TOO_MANY)
의존
- 들어오는 것: boot(명령·상태 등록)
- 나가는 것: ai(`board`·실행·`run::runnable`·`run::ImageExt`·분류·`conn::short_name`·`conn::CONNS`·`conn::sub_order`·model·`usage::UsageCache::resume`(성공 이벤트 직전 401 쉼 해제), 테스트는 `ai::fake_cli`)·settings(`SettingsStore::get()`·`Prefs::choice` 읽기만)·presets(`load`)·templates(`load`·`candidates`)·assets(`TmpAssets::get`, `from_tmp`)·skills(`SkillStore`·`for_request`·`Place`·`Picked`·`BUILTIN_COUNT`)·logging(`job_scope`)·popeditor-core
- 금지: projects·fonts 참조, settings·skills 쓰기, ai::usage 의 resume 밖 함수, `#[cfg]`(OS 분기는 platform), 프롬프트·키를 argv 에 두기, 오류 params 에 화면용 글자 싣기(F14 — 문구 키·id·숫자만, field 는 `L_FIELD_*`)

| 파일 | 역할 |
|---|---|
| select.rs · select_tests.rs · pick.rs | 제공자 결정 `Providers{board}`·`resolve(id)`: `"auto"`·빈 값·표 밖 id = E_NO_PROVIDER(자동 선택 없음, F22), 이름 있는 연결은 쓸 수 없어도 다른 연결로 바꾸지 않음(E_PROVIDER_UNUSABLE{provider = `L_CONN_<ID>` 키, status = 상태 키}), 구독 direct·키 Readable·`retry_other`(D3, 고정 순서 `sub_order`). 재시도 대상은 `runs`(→ `ai::run::runnable`)로 방어용 거름 / 자동 템플릿 배정 |
| prompt.rs · edit_prompt.rs (+ *_tests.rs) | 생성 / 수정 stdin 문서, 256KiB 상한(→ E_RANGE, 스킬 구역 포함). 믿을 수 없는 글은 한 줄 JSON 안에만, 경로·키·자산 키 없음. `clean`: 제어·방향·폭 없는 문자·변형 선택자 지움(ZWJ·ZWNJ 는 둠). 언어 규칙(F14, T14.6). 첨부 전달 `Delivery`: Files(CLI)·Inline(HTTP 이미지 본문, SVG 만 설명)·Text. 입력에 `skills: &[Picked]`·`seed`(D4). 지시문 한국어 글은 T14.9 허용 목록. `prompt_golden_tests.rs` 가 `tests/fixtures/prompt/{generate,edit}.txt` 와 바이트 비교(T15.6) |
| skill_block.rs · skill_block_tests.rs | 스킬 구역 `render(skills, seed)`: 빈 목록이면 "", 아니면 머리 3줄 + 스킬마다 `<skill-<16hex> title="…">` 본문 `</skill-…>`(표지 splitmix64, 본문에 나오면 다시 뽑음, 본문 `<` → 전각 `＜`, 제목은 JSON 문자열). `</data>` 와 `<user_request>` 사이 / T15.6 |
| generate.rs · normalize.rs · assign.rs (+ generate_tests·generate_model_tests·generate_photo_tests·skills_generate_tests) | 생성: 시안 수 → choice 검사(CONNS) → 선택 → 모델·강도 → 배정 → 전달 방식 → 프롬프트 → `Run` → from_ai → apply_brand → conform → validate_design → M/N. `prepare` = `check_request` → `resolve_choice`. 스킬은 lifecycle `gather` 가 작업 스레드에서(칩 오류·합계 초과는 started 전 failed) / T15.5·T15.7 |
| edit.rs · edit_tests.rs · skills_edit_tests.rs | 수정: 스킬 `for_request(Place::Edit)` → 프롬프트 → attempts → parse_ops → apply_ops → validate_design → summarize_diff → `edited{provider, design, changes, skipped}`. 결과 요소 0 이면 거부. chat.json 불변 |
| attempts.rs | 생성·수정 공용 재요청 루프(형식 오류·BadEnvelope 만 1회) |
| commands.rs · commands_edit.rs (+ commands_tests·commands_edit_tests) | 명령·경계 검사. 생성 `accept` / 수정 `accept_edit`: 문장 → projectId → provider(연결 id 그대로, `"auto"` 는 경계에서 E_FORMAT — 메인 결정 2026-12-17) → choice → 바이트 상한 → preset·design 검증 → 스킬 칩 `chips`(개수·이름 ≤64자 → E_FORMAT field `L_FIELD_SKILLS`) → `Slot::take`. 이벤트 송신 래퍼가 보내기 전에 `resume_usage` |
| lifecycle.rs · lifecycle_tests.rs | 작업 수명 공용: `Slot`(작업 seed = getrandom)·`gather`(설정·스킬 읽기, 락 밖)·`providers`(작업마다 `board_of` 로 `ai::board` 한 번, 순서 `sub_order`)·`spawn_job`·`finish`, 마지막 이벤트 전에 자리 비움, 패닉 → E_IPC `failed` |
| mod.rs · events.rs · events_tests.rs | `JobStore`·`Cause`(`from_run`) / JobEvent started → retrying → done·edited / failed(코드·params·retryOther) / cancelled · `resume_usage`. 이벤트 `ProviderRef.name` 은 상표 이름 그대로 |
| conn_e2e_tests.rs · conn_leak_tests.rs · real_cli_bench.rs · real_cli_edit_bench.rs | 연결 7종 종단(요청 → select → `run_with`, CLI 는 가짜 CLI·HTTP 는 127.0.0.1 가짜 서버, `drive` 는 명령 송신 래퍼의 복제) · T12.8 가림 전 표식 0 / `#[ignore]` 실제 CLI 측정: 생성 60초 / 수정 30초 |
규칙
- 테스트는 흐름별 `<흐름>_tests.rs`, generate_tests.rs·commands_tests.rs·commands_edit_tests.rs·conn_e2e_tests.rs(460~490줄)에 더하지 않고 새 `_tests.rs` 로. 선택 판정 테스트는 select_tests.rs
- 요청 `choice?: {provider, model|null, effort|null}` — 이번 요청만, 설정 저장 안 함. 수정은 provider 가 요청과 다르면 E_FORMAT. 사용자 문자열은 카탈로그와 비교만
- 180초는 시도마다. 판정 순서: 취소 → 시간 초과 → 미설치 → 정상 → 한도 → 인증(CLI E_LOGIN·키 E_KEY) → E_CLI → 형식 오류. 자동 전환 없음
- 로그: 작업 스레드 `[j=]`, 종단 `jobs: provider= attempt= class= ms=`, 응답 원문은 DEBUG 앞 2KiB 만. 스킬은 개수만

테스트: `cargo test -p popeditor jobs` — T5.x·T6.x·T7.1·T7.3·T7.4·T7.6~T7.9·T12.2·T12.3·T12.8·T12.21·T14.5·T14.6·T15.5~T15.7·T22.3(자동·빈 값 E_NO_PROVIDER·이름 있는 연결 그대로)·연결 7종 종단(conn_e2e)·T13.3 · 실측 `POPEDITOR_REAL_CLI=claude cargo test -p popeditor --lib real_cli_ -- --ignored --nocapture`
