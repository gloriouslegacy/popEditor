# app/src-tauri/src/jobs — AI 작업 조율 (F5·F6, 이후 F7)
역할: 시안 생성 흐름(제공자 결정·템플릿 배정·프롬프트·실행·정규화·재요청·진행 이벤트·취소)이 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§3·§4·§5 · docs/design/baseline.md D3(jobs → settings 읽기 추가)·D6-1 · docs/design/ai-cli.md · 명세 F5·F6

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `jobs_generate(request, onEvent)`(작업 ID 16hex 반환, Channel 이벤트)·`jobs_cancel` · `JobStore`(boot manage, 동시 1개, 2번째는 E_TOO_MANY)

의존
- 들어오는 것: boot(명령·상태 등록)
- 나가는 것: ai(실행·분류·usable, 테스트는 `ai::fake_cli`)·settings(`SettingsStore::get()` 읽기만)·presets(`load`)·templates(`load`·`candidates`)·assets(`TmpAssets::get` → 키 확장자로 ImageExt, `from_tmp`)·popeditor-core
- 금지: projects·fonts 참조, settings 쓰기, `#[cfg]`(OS 분기는 platform), 프롬프트·키를 argv 에 두기

| 파일 | 역할 |
|---|---|
| select.rs · pick.rs | 제공자 결정 `resolve`(E_NO_PROVIDER·E_PROVIDER_UNUSABLE + 상태 글자)·재시도 대상(순수) / 자동 템플릿 배정(방향, 정사각은 전부, 서로 다름, 시드 인자) |
| prompt.rs · prompt_tests.rs | stdin 문서(규칙·브랜드 킷·템플릿 뼈대·첨부 설명·이미지 텍스트 대체·사용자 프롬프트), 256KiB 상한(→ E_RANGE). 믿을 수 없는 글은 한 줄 JSON 안에만·숨은 글자 제거(ZWNJ·ZWJ 남김, 필수 문구 원문), 경로·키·자산 키 없음 |
| generate.rs · normalize.rs(하위) · generate_tests.rs | 시안 수 1..=4 → auto+authOverride 거부 → 선택 → 배정·fit_to → 프롬프트 → `Run` → from_ai → apply_brand → conform → validate_design → 형식 오류·BadEnvelope 만 1회 재요청 → 요청 수까지, 일부 성공 M/N. 테스트 498줄 — 더 넣으면 분할 |
| commands.rs · commands_tests.rs | 명령 경계 `accept`(프롬프트 trim 1~2000·요청당 첨부 ≤10(E_TOO_MANY)·키 형식·tmp 조회·authOverride "apiKey" 만) → 자리 잡기 → spawn_blocking 에서 gather·run_job(락 밖), 마지막 이벤트 전에 자리 비움, 준비 중 취소 → cancelled, 패닉 → E_IPC 실패 이벤트 |
| mod.rs · events.rs | `JobStore`·`Cause`(`from_run`) / JobEvent started → retrying → done(provider·시안·경고 객체) / failed(코드·params·retryOther·retryKey) / cancelled |

규칙
- N안은 CLI 한 번 호출. 180초는 시도마다. 진행 단계는 세 제공자 모두 `stepped:false`(경과 초·막대만, 사용자 확정)
- 판정 순서: 키를 읽을 수 없음(E_KEY_READ, CLI 실행 안 함) → 취소 → 시간 초과 → 미설치 → 정상 → 한도 → 인증(API 키면 E_KEY, 계정이면 E_LOGIN) → E_CLI → 형식 오류. 자동 전환 없음
- `authOverride:"apiKey"` 는 제공자 id 지정 요청에만(auto 와 함께면 E_REQUIRED), `resolve` 와 `RunInput.auth` 에 같은 값. 이미 API 키 방식이면 retryKey false. 설정은 바꾸지 않는다
- 로그: 작업 스레드는 `[j=<작업ID>]`. 종단 `jobs: provider=<id> attempt=<n> class=<코드> ms=<n> designs=<M>/<N>`(exit 는 RunError 에 칸이 없어 미정) · 일부 성공이면 버린 안마다 WARN · 응답 원문은 DEBUG(ai_wire) 앞 2KiB 만

테스트: `cargo test -p popeditor jobs` — T5.1·T5.2·T5.3(첨부 조회)·T5.4·T5.5·T5.7·T5.8·T5.11·T6.2·T6.3~T6.7(Run 대역·가짜 CLI)
