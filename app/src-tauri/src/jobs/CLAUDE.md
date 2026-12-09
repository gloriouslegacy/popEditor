# app/src-tauri/src/jobs — AI 작업 조율 (F5·F6, 이후 F7)
역할: 시안 생성 흐름(제공자 결정·템플릿 배정·프롬프트·실행·정규화·재요청·진행 이벤트·취소)이 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§3·§4·§5 · docs/design/baseline.md D3(jobs → settings 읽기 추가) · docs/design/ai-cli.md · 명세 F5·F6

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `jobs_generate`(작업 ID 반환, Channel 이벤트)·`jobs_cancel` · `JobStore`(boot manage, 동시 1개)

의존
- 들어오는 것: boot(명령·상태 등록)
- 나가는 것: ai(실행·분류·usable)·settings(`SettingsStore::get()` 읽기만)·presets(`load`)·templates·assets(tmp 메타)·popeditor-core(정규화·검증·경고)
- 금지: projects·fonts 참조, settings 쓰기, `#[cfg]`(OS 분기는 platform), 프롬프트·키를 argv 에 두기

| 파일 | 역할 |
|---|---|
| select.rs | 제공자 결정 `resolve(requested, auth_override)`(자동/지정·E_NO_PROVIDER·지정한 제공자가 사용 불가면 E_PROVIDER_UNUSABLE + 상태 글자)·다른 제공자 대상·API 키 재시도 표시 조건(순수) |
| pick.rs | 자동 템플릿 배정(프리셋 방향, 정사각은 전부, 서로 다른 템플릿, 난수 인자) |
| prompt.rs · prompt_tests.rs | stdin 문서 조립(규칙·브랜드 킷·템플릿 뼈대·첨부 설명·이미지 텍스트 대체·사용자 프롬프트), 256KiB 상한(`PromptTooLarge`). 믿을 수 없는 글은 한 줄 JSON 안에만(`<` → `<`), 경로·키·자산 키 없음 |
| generate.rs · generate_tests.rs | 흐름: 선택 → 배정 → 프롬프트 → Run → 정규화(from_ai → apply_brand → conform) → 형식 오류 1회 재요청 → 일부 성공 M/N. `Run` 트레이트 대역으로 테스트 |
| mod.rs · events.rs | 명령·JobStore / JobEvent(started·retrying·done·failed·cancelled) |

규칙
- N안은 CLI 한 번 호출. 180초는 시도마다. 진행 단계는 세 제공자 모두 `stepped:false`(경과 초·막대만, 사용자 확정)
- 판정 순서: 키를 읽을 수 없음(E_KEY_READ, CLI 실행 안 함) → 취소 → 시간 초과 → 미설치 → 정상 → 한도 → 인증(API 키면 E_KEY, 계정이면 E_LOGIN) → E_CLI → 형식 오류. 자동 전환 없음
- `authOverride:"apiKey"` 는 그 요청만이고 제공자를 id 로 지정한 요청에만 허용(auto 와 함께 오면 거부). `resolve` 와 `RunInput.auth` 에 같은 값을 넘긴다(테스트로 고정). 설정은 바꾸지 않는다
- 로그 `[j=<작업ID>] jobs: provider=<id> attempt=<n> exit=<n> class=<코드> ms=<n> designs=<M>/<N>`. 응답 원문은 Debug + redact

테스트: `cargo test -p popeditor jobs` — T5.1·T5.2·T5.4·T5.5·T5.7·T5.8·T5.11·T6.3~T6.7(Run 대역·가짜 CLI)
