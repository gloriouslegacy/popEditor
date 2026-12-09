# app/src-tauri/src/jobs — AI 작업 조율 (F5·F6, 이후 F7)
역할: 시안 생성 흐름(제공자 결정·템플릿 배정·프롬프트·실행·정규화·재요청·진행 이벤트·취소)이 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§3·§4·§5 · docs/design/baseline.md D3(jobs → settings 읽기 추가)·D6-1 · docs/design/ai-cli.md · 명세 F5·F6 · 분할 docs/nav-drafts/s4-review.md §4 S2·S3

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `jobs_generate(request, onEvent)`(작업 ID 16hex 반환, Channel 이벤트)·`jobs_cancel` · `JobStore`(boot manage, 동시 1개, 2번째는 E_TOO_MANY)

의존
- 들어오는 것: boot(명령·상태 등록)
- 나가는 것: ai(실행·분류·usable·model, 테스트는 `ai::fake_cli`)·settings(`SettingsStore::get()`·`Prefs::choice` 읽기만)·presets(`load`)·templates(`load`·`candidates`)·assets(`TmpAssets::get`, `from_tmp`)·popeditor-core
- 금지: projects·fonts 참조, settings 쓰기, `#[cfg]`(OS 분기는 platform), 프롬프트·키를 argv 에 두기

| 파일 | 역할 |
|---|---|
| select.rs · pick.rs | 제공자 결정 `resolve`(E_NO_PROVIDER·E_PROVIDER_UNUSABLE + 상태 글자)·재시도 대상(순수) / 자동 템플릿 배정(방향, 정사각은 전부, 사진 첨부면 사진 자리 템플릿만 — 없으면 전체, 이웃 시안 서로 다름, 시드 인자) |
| prompt.rs · prompt_tests.rs | stdin 문서(규칙·브랜드 킷·템플릿 뼈대·첨부 설명·사진 지시 줄(고정 문구+첨부 번호만)·이미지 텍스트 대체·사용자 프롬프트), 256KiB 상한(→ E_RANGE). 믿을 수 없는 글은 한 줄 JSON 안에만, 경로·키·자산 키 없음. `is_photo`(원래 이름 확장자 pdf·ai 아님)·`has_photo_slot`(logo 아닌 이미지 자리) |
| generate.rs · normalize.rs · assign.rs(하위) · generate_tests.rs · generate_model_tests.rs · generate_photo_tests.rs | 시안 수 1..=4 → auto+authOverride 거부 → choice.provider 검사 → 선택 → 모델·강도(실행 대상 == choice.provider 면 validate, 다르면 그 제공자 설정값 + INFO) → 배정·fit_to(assign) → 프롬프트 → 사진 자리 없는 템플릿은 conform 용 사본에만 빈 사진 자리 1개(사본은 저장·응답 금지) → `Run` → from_ai → apply_brand → conform → validate_design → 형식 오류·BadEnvelope 만 1회 재요청 → M/N |
| commands.rs · commands_tests.rs | 명령 두 개·`GenerateRequest`·경계 `accept`(프롬프트 trim 1~2000·첨부 ≤10·키 형식·tmp 조회·authOverride "apiKey" 만)·첨부 확인 |
| lifecycle.rs | 작업 수명(F5·F7 공용): `Accepted` 자리 → spawn_blocking 에서 `gather`(재료 `Inputs`, 설정 스냅샷 락 밖)·키 상태·`run_job`·`execute` → `send` 이벤트, 마지막 이벤트 전에 자리 비움, 준비 중 취소 → cancelled, 패닉 → E_IPC `failed` |
| mod.rs · events.rs | `JobStore`·`Cause`(`from_run`) / JobEvent started → retrying → done / failed(코드·params·retryOther·retryKey) / cancelled |
| real_cli_bench.rs | `#[ignore]` 실제 CLI 60초 측정(`POPEDITOR_REAL_CLI=claude`, 시안 저장 `POPEDITOR_BENCH_OUT`), 입력 `app/src-tauri/tests/fixtures/product.png` |

규칙
- 테스트: generate_tests.rs(500줄)에 더하지 않는다. 새 흐름은 `generate_<흐름>_tests.rs`(S3)
- 요청 `choice?: {provider, model|null, effort|null}` — provider 필수, 강도 지원 제공자는 effort 필수. 사용자 문자열은 카탈로그와 비교만
- N안은 CLI 한 번 호출. 180초는 시도마다. 진행 단계는 세 제공자 모두 `stepped:false`
- 판정 순서: E_KEY_READ(CLI 실행 안 함) → 취소 → 시간 초과 → 미설치 → 정상 → 한도 → 인증(API 키면 E_KEY, 계정이면 E_LOGIN) → E_CLI → 형식 오류. 자동 전환 없음
- `authOverride:"apiKey"` 는 제공자 id 지정 요청에만(auto 와 함께면 E_REQUIRED). 설정은 바꾸지 않는다
- 로그: 작업 스레드는 `[j=<작업ID>]`. 종단 `jobs: provider=<id> attempt=<n> class=<코드> ms=<n> designs=<M>/<N>` · 일부 성공이면 버린 안마다 WARN · 응답 원문은 DEBUG 앞 2KiB 만

테스트: `cargo test -p popeditor jobs` — T5.1~T5.5·T5.7·T5.8·T5.11·T5.12·T5.13(백엔드)·T6.2~T6.7 · 실측 `POPEDITOR_REAL_CLI=claude cargo test -p popeditor --lib real_cli_bench -- --ignored --nocapture`
