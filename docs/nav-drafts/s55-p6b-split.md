# P6b(auth 제거) 발주 분할안 — 초안 (2026-12-10, architect)

근거: 명세 F12(D1·D3·D4) · docs/design/connect.md V-2·V-3·공개 명령 표 · s55-structure.md §1 V-2·V-3·§3·§6(P6·P23·P24) · settings·jobs·ai·ipc·features/{settings,generate,editor} 안내 파일. 기준 커밋 9a8d115.
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`.

## 0. 결론 요약
- 발주 12건(p6b1~p6b12) + 메인 직접 1건(p6b0, json). Rust 8건 · TS 4건. **TS 묶음은 Rust 와 파일이 겹치지 않아 병렬로 돌릴 수 있다**(messages.ko.json 만 순서 제약).
- 발주마다 5파일 이하이면서 매번 `cargo test` 가 통과하는 순서는 **없다** [실측]. `Providers`·`Request`·`EditRequest`·`Accepted`·`RunInput` 구조체 칸을 jobs 테스트 7개 파일이 직접 리터럴로 만든다. 칸 하나를 지우면 코드 7개와 테스트 7개가 함께 깨진다. 그래서 아래처럼 **연속 묶음**을 둔다.
  - 코드 발주: 끝에 `cargo clippy -p popeditor --lib -- -D warnings` + `cargo fmt --all --check` 확인
  - 테스트 발주: 끝에 전체 검사(`cargo clippy --workspace --all-targets` · `cargo test --workspace`)
  - 묶음 중간에는 커밋하지 않는다.
- P6b 는 s55-structure §6 의 **P23 전체와 P24 의 요청·이벤트 부분을 흡수**한다. P24 에 남는 것(T6.1 11종 중 E_NETWORK·E_AI_BUSY, T7.9)은 P8 뒤로 간다 [제안 — 메인이 §6 표 갱신].

## 1. 의존 순서
```
p6b0(메인, messages 추가)
 ├─ Rust:  [p6b1 → p6b2(lib 확인) → p6b3 → p6b4 ✔] → { p6b5 ✔ ∥ p6b6 ✔ } → [p6b7 → p6b8 ✔]
 └─ TS:    [p6b9 → p6b10 → p6b11 → p6b12 ✔]   (Rust 와 병렬, 단 p6b12 는 p6b0 뒤)
```
✔ = 전체 검사가 통과하는 커밋 지점. `[ ]` = 연속 묶음(중간 커밋 없음, 같은 발주를 끊지 않고 이어서 낸다).
- TS 묶음은 각 발주 끝에 `npm test` 가 통과한다(vitest 는 타입을 보지 않음). `npm run typecheck`·`lint` 는 p6b12 끝에서 통과한다 [실측 package.json `tsc --noEmit`·테스트 픽스처가 `(): ProviderRowDto =>` 반환 타입을 붙여 남는 칸이 타입 오류].
- 실행 중 앱의 Rust·TS 짝: Rust 가 먼저 바뀌어도 `retryKey` 칸이 없으면 버튼이 숨고, `authOverride` 는 serde 가 무시한다(`deny_unknown_fields` 없음 [실측]). 반대로 TS 가 먼저 바뀌는 쪽이 더 부드럽다. **푸시는 Rust·TS 두 묶음이 끝난 뒤 한 번**에 하는 것을 권한다 [제안].

## 2. 발주 표
| 이름 | 완료 기준(1개) | 수정 파일(≤5) | 선행 | 병렬 |
|---|---|---|---|---|
| p6b0 | messages.ko.json 에 `L_SUB_*` 9개 추가(문구는 F12 카드 상태 글자 원문, §3-2). 메인 직접(json) 또는 documenter | shared/messages.ko.json | — | 모두와 |
| p6b1 | (묶음 A 코드 1/2) jobs 선택을 연결 id·`ai::board` 기반으로 바꾼다. authOverride·retryKey 를 지운다(§3-1) | jobs/select.rs · jobs/select_tests.rs(새) · jobs/lifecycle.rs · jobs/events.rs · ai/overview.rs | p6b0 | TS 묶음 |
| p6b2 | (묶음 A 코드 2/2) 요청·실행 경계에서 auth 를 지운다. 끝에 **lib clippy·fmt 통과** | jobs/commands.rs · jobs/commands_edit.rs · jobs/generate.rs · jobs/edit.rs · ai/run.rs | p6b1 | TS 묶음 |
| p6b3 | (묶음 A 테스트 1/2) 픽스처를 새 `ProviderInputs{board, choices}` 와 새 Request 모양으로 고친다. auth 테스트를 지운다 | jobs/generate_tests.rs · jobs/edit_tests.rs · jobs/lifecycle_tests.rs · jobs/attempts.rs(안쪽 테스트) · jobs/commands_tests.rs | p6b2 | TS 묶음 |
| p6b4 | (묶음 A 테스트 2/2) **전체 검사 통과** ✔ | jobs/commands_edit_tests.rs · jobs/real_cli_bench.rs · jobs/real_cli_edit_bench.rs · ai/run_tests.rs | p6b3 | TS 묶음 |
| p6b5 | ai 분류에서 auth 를 지운다: `classify(out)`·`classify_failure` 의 인증 문구는 늘 Login, `auth_error` 삭제, run.rs payload 인자 정리. 전체 검사 ✔ | ai/provider.rs · ai/claude.rs · ai/codex.rs · ai/agy.rs · ai/run.rs | p6b4 | p6b6 · TS |
| p6b6 | keys 옛 id 대응을 지우고 키링 조회를 한 번으로 줄인다(§3-3). 전체 검사 ✔ | ai/keys.rs · ai/keys_tests.rs · settings/commands.rs · settings/conn_commands.rs · settings/commands_tests.rs | p6b4 | p6b5 · TS |
| p6b7 | (묶음 B 코드) settings 에서 `AuthMode`·`Prefs.auth`·`SettingsStore::set_auth`·`settings_set_auth`(lib.rs 등록 포함)·delete_key 되돌리기·`ProviderRowDto.auth`·`auth_kind`·`check_id`·`is_known`·`known_ids` 를 지운다. build 는 새 `ai::overview(rows, order)`·`ai::usable(row)` 를 부른다 | settings/mod.rs · settings/store.rs · settings/commands.rs · settings/dto.rs · lib.rs | p6b5 · p6b6 | TS |
| p6b8 | (묶음 B ai+테스트) `AuthKind` 삭제, `usable(row)`·`compute(rows, order)`, `Unusable::{KeyMissing,KeyLocked}` 삭제, 재수출 정리. **전체 검사 통과** ✔ | ai/overview.rs · ai/mod.rs · ai/overview_tests.rs · settings/store_tests.rs · settings/commands_tests.rs | p6b7 | TS |
| p6b9 | (묶음 T 1/4) ipc 설정 타입: `setAuth`·`AuthMode`·`ProviderRowDto.auth` 를 지우고 픽스처 3개에서 `auth` 를 뺀다. npm test ✔ | ipc/settings.ts · ipc/ipc.test.ts · features/settings/providerError.test.ts · features/generate/provider.test.tsx · shell/AppFrame.test.tsx | — | Rust |
| p6b10 | (묶음 T 2/4) 생성 실패 화면의 'API 키로 재시도'(D1)와 `authOverride`·`retryKey` 를 지운다. npm test ✔ | ipc/jobs.ts · features/generate/useGenerateJob.ts · features/generate/FailPanel.tsx · features/generate/job.test.tsx · features/generate/model.test.tsx(+픽스처 auth) | p6b9 | Rust |
| p6b11 | (묶음 T 3/4) 편집기 `useEditJob` 의 authOverride 인자와 `"key"` 재시도를 지운다. npm test ✔ | features/editor/useEditJob.ts · editJob.test.ts · chat.test.tsx · chip.test.tsx · undo.test.tsx(+픽스처 auth·retryKey) | p6b10 | Rust |
| p6b12 | (묶음 T 4/4) 설정 화면의 인증 select 를 지우고 키 칸 id 를 바꾼다(§3-4). 안 쓰는 문구 3개를 지운다. **typecheck·lint·npm test 통과** ✔ | features/settings/aiStore.ts · ProviderRow.tsx · settings.logic.test.ts · SettingsDialog.test.tsx · shared/messages.ko.json(`L_AI_AUTH_ACCOUNT`·`L_AI_AUTH_API_KEY`·`L_GEN_RETRY_KEY` 삭제) | p6b11 · p6b0 | Rust(단 p6b0 과 겹치지 않게) |

- 같은 파일 겹침: ai/overview.rs(p6b1·p6b8) · ai/run.rs(p6b2·p6b5) · settings/commands.rs·commands_tests.rs(p6b6·p6b7·p6b8) · messages.ko.json(p6b0·p6b12). 모두 위 순서상 차례로 돈다. p6b5 와 p6b6 은 겹치지 않는다 [실측 파일 목록].
- effort: p6b9·p6b3·p6b4 는 대부분 기계적이다(픽스처 칸 삭제). 그래도 판정이 섞여 있어(테스트 의미 유지) 기본값을 권한다. p6b0 만 판단이 없다.

## 3. 결정 내용(발주에 그대로 넘길 것)
### 3-1. jobs 선택(p6b1·p6b2) [제안]
- `Providers` 는 `&Board` 하나를 갖는다. `ProviderInputs`·`Inputs` 의 `rows·order·auth·keys` 는 `board: Board` 로 바꾼다(`choices` 는 그대로, 키는 CONNS 8종). lifecycle 은 `ai::board(&Inputs{rows, keys: 키링 항목이 있는 연결 5개의 상태, non_sub: &[], logging_in: None, disabled, order})` 를 작업마다 한 번 만든다.
- `resolve("auto")` = `board.auto`. 없으면 E_NO_PROVIDER(T12.1: 구독만).
- `resolve(<id>)`: CONNS 에 없으면 NoProvider(지금 의미 유지). 구독은 `SubState::direct()` 이면 통과, 아니면 사용 불가. 키·무료 연결은 `KeyState::Readable` 이면 통과, 아니면 사용 불가.
- `retry_other` = `board.retry_target(current)`(D3). ai/overview.rs 의 `expect(dead_code, reason = "P23 이 호출")` 을 지운다. `retry_key` 와 그 테스트(t6_6)는 지운다.
- 이름: `ProviderRef::of`·`Refused::app_error`·generate `Plan.name`·edit 이름은 `text(conn.label_key)`(연결 짧은 이름)로 바꾼다. 지금은 `PROVIDERS.display_name`("ChatGPT/Codex")이고, 키·무료 연결에는 이 이름이 없다 [실측]. `ai::run` 의 `RunError.provider` 도 p6b2 에서 같은 이름으로 맞춘다(테스트 3곳 [실측 grep]).
- generate 의 choice provider 검사·이미지 입력 여부는 `PROVIDERS` 대신 `CONNS`(`image_input`)로 본다. commands_edit 의 provider 검사도 `CONNS` 로 본다(auto 불가는 그대로).
- `RunInput.auth`·`run.rs key_env`·`LoadKey` 인자를 지운다. p6b2 에서 payload 는 `classify(out, AuthKind::Account)` 를 넘기고, p6b5 가 이 인자를 지운다.
- `ai::run::Cause::KeyRead` 는 이제 운영 코드에서 만드는 곳이 없다. 질문 Q3 의 권장안대로 남기고 `cfg_attr(not(test), expect(dead_code, reason = "P8 HTTP 키 읽기가 만듦"))` 을 붙인다. p6b5 이후 `RunErrorKind::Key` 도 같은 처리를 한다.
- **P8 전 과도기**: HTTP 연결(chatgpt·anthropic·openai·google·openrouter)을 고르거나 재시도 대상이 되면 판정은 통과한다. 그러나 `ai::run` 이 PROVIDERS 에서 찾지 못해 E_NO_PROVIDER 가 된다 [실측 run_with]. 화면은 아직 이 연결들을 내놓지 않아 개발 중에만 보인다 [추정]. P8 이 run 분기를 넣으면 사라진다.

### 3-2. E_PROVIDER_UNUSABLE 상태 글자(p6b0·p6b1) [제안 — Q2]
- 구독: `SubState` → `L_SUB_CHECKING`·`L_SUB_NOT_INSTALLED`·`L_SUB_LOGIN_NEEDED`·`L_SUB_LOGGING_IN`·`L_SUB_CONNECTED`·`L_SUB_NOT_SUBSCRIPTION`·`L_SUB_CHECK_FAILED`·`L_SUB_FREE_BLOCKED`·`L_SUB_DISABLED`. 문구는 F12 원문(`확인 중…` … `이 앱에서 쓰지 않음`)이다. 화면 F5 가 같은 키를 다시 쓴다.
- 키 연결: Missing → `L_AI_STATUS_KEY_MISSING`, Locked → `L_AI_STATUS_KEY_LOCKED`(기존 키).
- 옛 `select::status_key`(Unusable → L_AI_STATUS_*)는 지운다. settings 옛 행의 `Unusable` 은 p6b8 까지 남는다.

### 3-3. keys·build(p6b6) — 검토 중간 지적 4번
- keys.rs `conn()` 의 `claude→anthropic`·`codex→openai` 대응을 지운다. `check_key_id` 는 `Group::Key` 만 받는다(옛 `check_id` 폴백 삭제).
- **build 키링 중복 조회 해소**: `shown_key` 를 키링 항목이 있는 연결 5개에 한 번만 부른다. 그 map 을 `board_dto` 에 넘긴다. 옛 행(claude·codex·agy)의 keyLast4·keyLocked·keySupported 는 **같은 키링 항목을 쓰는 연결**에서 가져온다(`key_target == "popeditor:<옛 id>"` → claude=anthropic, codex=openai, agy=없음). 그러면 새 대응표가 필요 없다. 지금은 옛 행 3번 + 연결 5번 = 8번 조회하고, 그중 `popeditor:claude`·`popeditor:codex` 를 두 번씩 읽는다 [실측 commands.rs build·conn_commands.rs board_dto]. 바꾼 뒤에는 5번이다.
- commands_tests 의 set_auth 테스트(p6b8 에서 지움)는 FakeKeys 에 키를 직접 심는 정도로만 고친다(최소 수정).

### 3-4. 설정 화면 키 칸(p6b12) [제안 — Q4]
- ProviderRow 키 등록·삭제는 `saveKey/removeKey(<키 연결 id>)` 로 보낸다. 화면 상수 `{claude: "anthropic", codex: "openai"}` 를 ProviderRow 안에 두고, F6(ProviderRow 삭제)에서 함께 지운다. 인증 select·`setAuth`·`L_AI_AUTH_*` 는 지운다.

### 3-5. 검토 중간 지적 4번 권장 결정
| 지적 | 권장 | 근거 |
|---|---|---|
| delete_key("anthropic") 가 auth 를 되돌리지 않음 | **p6b7 에서 auth 와 함께 사라진다**. 별도 수정은 하지 않는다 | 되돌리기는 `prefs.auth.get(<키 id>)` 를 보는데, auth 의 키는 CLI id(claude)라 anthropic 으로는 찾지 못한다 [실측 commands.rs:192]. p6b4 뒤에는 jobs 가 auth 를 읽지 않아(§3-1) p6b7 까지 남은 영향은 옛 행 표시뿐이다 [추정] |
| build 키링 중복 조회 | **p6b6 에서 한 번 조회 map 으로 바꾼다** | §3-3 |
| set_enabled 오류 field `provider`→`id` | **`provider` 를 유지한다**. 규칙은 "E_FORMAT field = IPC 인자 이름"으로 적는다 | set_enabled 의 IPC 인자는 `provider`, save/delete_key 는 `id`, set_order 는 `order` 로 이미 인자 이름과 같다. 어긋난 것은 set_model 하나다(인자 `provider`, 오류 `id` [실측 mod.rs:133]). set_model 은 P14(model_commands 수정)에서 `provider` 로 맞춘다 [제안]. 파일 0개 |

## 4. 줄 수 예측(상한 350·테스트 500) [추정, 지금 줄 수는 실측 wc]
- 넘칠 파일은 없다. 대부분 줄어든다. jobs/select.rs 319 → 코드 약 130 + select_tests.rs(새) 약 250. 안쪽 테스트를 그대로 두면 350 을 넘을 위험이 있어 처음부터 나눈다(P23 계획과 같음).
- **jobs/generate_tests.rs 는 지금 정확히 500줄이다** [실측]. p6b3 에서는 줄기만 해야 한다(auth 테스트 약 25줄 삭제). 새 시험(연결 id 판정·T12.1·T12.21·키 연결·쓰지 않음)은 select_tests.rs 에 둔다.
- settings/commands_tests.rs 477 → p6b6 에서 비슷하게 유지, p6b8 에서 set_auth 테스트를 지워 약 370. store_tests.rs 469 → 약 440. overview_tests.rs 376 → 약 350. ai/run_tests.rs 334 → 약 290.
- TS 19개 파일은 모두 449줄 이하이고 줄어든다 [실측 wc].

## 5. 손대지 않는 것
- projects·core(`lastProvider` 형식 불변, V-2) · settings.json 형식(v2 에는 이미 auth 가 없다, migrate.rs 그대로) · ai/http/* · ai/conn.rs·catalog · exec.rs(`KNOWN_KEY_ENVS` 그대로) · `PROVIDERS.key_env`(옛 행 keySupported 가 F6 까지 씀) · 옛 화면 값 `rows·badge·defaultProvider`(F6·F10 에서 지움) · TS ConnBadge 의 `keyMissing·keyLocked` 문구 표(F10 에서 정리).

## 6. 대안
| 안 | 얻는 것 | 포기하는 것 | 판정 |
|---|---|---|---|
| **A(권장) — 위 12건 + 연속 묶음 3개** | 발주마다 5파일 이하. 묶음 A 의 중간 지점(p6b2 lib 검사)을 확인할 수 있다 | 묶음 중간 발주(p6b1·p6b3·p6b7)는 그 발주만으로는 컴파일을 확인하지 못한다. 묶음 실패 시 되돌리는 단위가 2~4건이다 | 권장 |
| B — 파일 상한 예외: 6건(jobs 코드 10 · jobs 테스트 10 · ai 분류 5 · keys 5 · settings 10 · TS 19→2건) | 매 발주 끝이 늘 전체 통과 | 발주 하나가 10파일이 되어 타임아웃·재발주 위험이 크고 검토 diff 도 커진다. 규칙(5개)을 어긴다 | 비권장 |
| C — 다리 코드(옛 칸을 남기고 `expect(dead_code)`) | 묶음 없이 매번 통과 | 구조체 칸 삭제는 테스트 리터럴 컴파일 오류라 expect 로 막을 수 없다. 칸마다 `Default`·생성 함수를 먼저 넣는 준비 발주가 늘어난다 | 비권장 |

## 7. 메인이 물을 것
- Q1 중간 상태: (권장) 연속 묶음 / 파일 상한 예외(B) / 묶음 대신 한 implementer 가 이어서 처리
- Q2 상태 글자: (권장) `L_SUB_*` 9개를 지금 추가(F12 카드 글자) / 옛 `L_AI_STATUS_*` 유지 + `L_AI_STATUS_DISABLED` 1개(만료·안 됨 구분 유지, F12 글자와 다름)
- Q3 `Cause::KeyRead`·`RunErrorKind::Key`: (권장) 남기고 expect(reason P8) / 지우고 P8 이 다시 만듦(p6b2 에 jobs/mod.rs 가 더해져 6파일)
- Q4 옛 행 키 칸: (권장) 화면 상수로 키 연결 id 보냄 / 백엔드 옛 행 DTO 에 `keyConn` 칸(ai/mod.rs·dto.rs 가 더해짐) / 지금 키 칸 삭제(F6 까지 키 입력 불가·T2.8 화면 시험 공백)

## 8. 확인 못 한 것
- conn_tests.rs 가 키 조회 횟수를 세는지는 보지 않았다 [모름]. 센다면 p6b6 이 6파일이 된다. 그때는 build 한 번 조회 부분을 p6b7 로 옮긴다.
- OpenRouter(무료) 키 없음의 상태 글자: `API 키 없음` 과 `로그인 필요` 중 무엇인지 [모름]. 권장은 `L_SUB_LOGIN_NEEDED` 이다. F12 는 OpenRouter 를 로그인으로 연결한다.
- P24 의 T7.9 내용은 읽지 않았다 [모름].
- rustfmt 가 없는 `#[path]` 모듈 파일에서 실패하는지는 실측하지 않았다 [추정]. 그래서 select_tests.rs 를 p6b1 에서 만든다.
- 이후 안내 파일 갱신(jobs·settings·ai·ipc·features/settings·generate CLAUDE.md, src-tauri 명령 목록)은 메인 몫이다.
