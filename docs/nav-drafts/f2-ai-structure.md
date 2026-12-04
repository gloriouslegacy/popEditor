# F2 AI 제공자 상태·설정 — 구조안 (초안, architect 2026-12-05)

> 근거: spec F2·F6, design/ai-cli.md, baseline D3·D4·D5·L83~L90, structure.md, app/src-tauri·ipc·features CLAUDE.md, 현 코드(redact.rs·logging.rs·platform/mod.rs·storage/mod.rs·lib.rs·Cargo.toml)
> 표시: [실측] 파일·명령 근거 · [추정] · [제안] · [모름]

## 0. 지금 코드에서 확인한 것
- `logging::format_line` 은 `redact(..., &[])` 로 패턴 가림만 한다. 주석 "비밀값 등록부가 아직 없어… F2 때 등록된 키를 넘긴다" [실측]. 등록부를 먼저 만들어야 한다
- `platform/mod.rs` 28줄, `fatal_dialog` 하나를 한 파일 안 `#[cfg]` 두 벌로 둔다 [실측]. baseline D4 는 `#[cfg(windows)]`/`#[cfg(not(windows))]` **파일** 분리가 방향
- `storage::write_atomic(path, bytes)` 가 있고, 상태는 boot setup 에서 `app.manage(...)` 한다 [실측]. `windows-sys 0.61` 은 이미 의존(MessageBoxW) [실측]
- CI 는 windows-2022 에서 `cargo test --workspace` 를 돌린다 [실측]. Windows 코드는 Linux clippy 로 검사되지 않는다. 로컬에 `x86_64-pc-windows-msvc` 타깃은 설치돼 있다 [실측]. 그 타깃의 `cargo check` 가 Linux 에서 통과하는지는 [모름]
- 설정 창은 화면이 아니라 어느 화면 위에나 뜨는 모달(#settings)이고, 배지(#connBadge)와 사이드바 설정에서 연다 [실측 prototype/index.html]

## 1. 결정 — 모듈 경계 (안 A, 권장)
의존: `boot → settings → (ai, storage) → (platform, redact, domain)`. `ai` 는 인프라층이라 storage·tauri 명령을 갖지 않는다. 기능 모듈이 ai 를 쓰는 방향이라 baseline 레이어와 맞다. 바뀌는 것은 D3 표 `settings` 의존에 `ai` 를 더하는 것 하나 [제안]

| 파일 | 역할 | 무엇이 바뀔 때 수정되나 |
|---|---|---|
| `ai/mod.rs` | `pub(crate)` 재수출 + **기능 표** `PROVIDERS`(id·표시 이름·명령 이름·키 env·이미지 입력) | 제공자 추가(V3)·기능 값 변화 |
| `ai/provider.rs` | `Provider` 트레이트, `StatusRow`·`Login`·`Plan`·`AuthMode`·`Prefs` 타입 | 제공자 계약 변화 |
| `ai/claude.rs`·`codex.rs`·`agy.rs` | 상태 인자, **순수** 파서 `parse_status(out, now)`, (단계 4) 실행 인자·응답 파서 | 그 CLI 출력·옵션 변화 |
| `ai/discover.rs` | PATH 다음 알려진 폴더 순서로 실행 파일 찾기(폴더 목록은 인자로 받음, 순수) | 탐색 규칙 |
| `ai/exec.rs` | 프로세스 실행: stdin(없으면 null)·env 넣기/빼기·stdout/stderr 스레드 수집·마감 시각·`platform::kill_tree` | 실행 방식(F6 취소 포함) |
| `ai/status.rs` | 3행 병렬 확인(행마다 `--version`+상태 합쳐 10초) + `StatusCache`(메모리, 단일 비행) | 확인 흐름·캐시 무효화 |
| `ai/overview.rs` | 기본 제공자·점 색·배지 계산(순수, `rows`+`Prefs`) | F2 표시 규칙 |
| `ai/keys.rs` | 키 검증(1~512·공백 불가)·끝 4자리·저장/읽기/삭제(platform 경유)·redact 등록 | 키 정책 |
| `settings/mod.rs` | Tauri 명령·`SettingsStore` 상태 | F2 화면 동작 |
| `settings/store.rs` | `settings.json` 읽기·`write_atomic` 쓰기·정규화(모르는 id 버림, 빠진 id 뒤에 붙임) | 설정 파일 형식 **(되돌리기 어려움)** |
| `platform/mod.rs` | 시그니처만 + `#[cfg]` 로 아래 파일 선택 | OS 함수 추가 |
| `platform/windows.rs` | `fatal_dialog`·`exe_names`(`.exe/.cmd/.bat`)·`known_bin_dirs`(`%LOCALAPPDATA%\agy\bin`·`%APPDATA%\npm` 등)·`prepare_child`(CREATE_NO_WINDOW)·`kill_tree` | Windows 동작 |
| `platform/windows_cred.rs` | CredWriteW/CredReadW/CredDeleteW(대상 이름 `popeditor:<id>`) | 자격 증명 API |
| `platform/other.rs` | 같은 시그니처: 프로세스 그룹·`kill -KILL -<pgid>`, 자격 증명은 **프로세스 메모리 맵**(개발·테스트 대역) | 비Windows 동작 |
| `redact.rs` | + 등록부 `register_secret`·`redact_registered`(std `RwLock`, import 추가 없음) | 가림 규칙 |

- 설정 파일: `settings.json` = `{formatVersion:1, ai:{order:["claude","codex","agy"], auth:{"claude":"account"}}}`. id 는 문자열(enum 아님). 그래서 V3 제공자 추가 때 settings·core 를 고치지 않는다. 파일 소유자는 settings 하나다. F9 마지막 출력 폴더도 이 파일의 다른 칸으로 들어온다 [제안]
- 끝 4자리는 파일에 저장하지 않는다. 확인 때 저장소에서 읽어 계산한다(Windows 에서 사용자가 지워도 어긋나지 않음). 시작 때 저장된 키를 읽어 redact 등록부에 올린다 [제안]
- 상태 확인은 **키 env 를 뺀 채** 실행한다(`env_remove(ANTHROPIC_API_KEY/OPENAI_API_KEY)`). 그래야 로그인 칸이 계정 상태를 그대로 보여 준다. stdin 은 null 이다(`-p` 가 입력을 기다리지 않게) [제안]
- 시계: `parse_status(out, now)` 처럼 `now` 를 인자로 받는다(D4). 실제 값은 status.rs 가 만든다
- 캐시: baseline 예외 ①을 따른다(시작 때·다시 확인 때만, 무효화 = 다시 확인·인증 방식 변경). 소유는 `ai::StatusCache` 다. 인증 방식만 바꾸면 CLI 를 다시 부르지 않고 overview 만 다시 계산한다 [제안]
- 외부 호출 경계: 타임아웃은 행당 10초(F2)·실행 180초(F6), 재시도는 상태 확인에 없다. 실패 모드는 spawn 실패 → 미설치, 마감 초과 → 확인 실패(그 자식 트리를 죽임), 해석 불가 → 확인 실패. 측정: `ai` target 로그 한 줄 `provider·step·exit·elapsed_ms·class`(작업 ID 는 F5 부터 `[j=]`)
- 실행 파일: Rust std 는 `.cmd/.bat` 를 그대로 띄운다(인자는 고정 문자열이고 프롬프트는 stdin). `.cmd` 는 cmd→node 로 손자가 생기므로 F2 타임아웃에도 `kill_tree` 가 필요하다 [추정 — Windows 실측은 단계 7]

## 2. 대안
- **안 B — `ai` 가 설정까지 소유**: `ai/prefs.rs` 가 `ai-settings.json` 을 쓰고 명령은 `ai_status`·`ai_set_order`… 이다. 얻는 것: AI 관련 변경이 모듈 1개에 모인다. 이름이 직관적이다. 포기하는 것: ai 가 인프라층인데 storage·명령을 가지게 되어 baseline D3(ai 의존 platform·redact·domain)를 바꿔야 한다. 설정 파일이 2개가 된다(F9 용은 따로). jobs 가 ai 를 쓸 때 저장소까지 끌려온다
- **안 C — 설정 타입을 core 에**: 저장 형식 타입을 core 에 두는 design-format 관례를 따른다. 포기하는 것: TS 와 공유하지 않고 render 도 안 쓰는 타입 때문에 core 가 커진다. id 를 enum 으로 두면 V3 가 core 까지 번진다. 지금은 불필요하고, 화면이 파일 형식을 직접 읽게 되면 그때 옮긴다
- 결론: A. 안내 문서 갱신 2건(baseline D3 표 settings 의존 +ai, structure.md settings 의존 +ai)을 메인이 승인해야 한다

## 3. Provider 트레이트 초안 (시그니처 수준)
```rust
pub(crate) trait Provider: Send + Sync {
    fn spec(&self) -> &'static ProviderSpec;            // id·표시 이름·명령 이름·key_env: Option<&str>·image_input
    fn status_args(&self) -> &'static [&'static str];   // claude ["auth","status","--json"] …
    fn parse_status(&self, out: &CliOutput, now: DateTime<Utc>) -> (Login, Plan); // 순수, 해석 불가 = CheckFailed
    // F6 자리(단계 4에서 추가, 지금 선언하지 않음):
    // fn run_args(&self, req: &RunRequest) -> Vec<OsString>;
    // fn classify(&self, out: &CliOutput) -> Result<String, RunErrorKind>; // E_LOGIN·E_LIMIT·E_KEY·E_CLI
}
pub(crate) struct CliOutput { pub code: Option<i32>, pub stdout: String, pub stderr: String }
pub(crate) enum Login { LoggedIn, Expired, LoggedOut, CheckFailed }  pub(crate) enum Plan { Free, Paid, Unknown }
```
- I/O(실행·마감·kill)는 `exec`/`status` 가 공통으로 맡고, 트레이트는 순수 메서드만 둔다. 그래서 파서 테스트에 프로세스가 필요 없다. `run(request, progress, cancel)` 은 exec 위에서 jobs 가 조립한다. baseline D4 의 `status()`·`run()` 은 이 분해로 구현한다 [제안]
- 판별 규칙 초안 [추정, 단계 7 Windows 에서 확정]
  - claude: `loggedIn` 이 false 면 안 됨, true 면서 `loginExpiresAt < now` 면 만료. `subscriptionType` 이 pro·max·team 이면 유료, free 면 무료, 그 밖은 알 수 없음
  - codex: 종료 0 이면 됨, 1+`Not logged in` 이면 안 됨, 그 밖은 확인 실패
  - agy: 종료 0 이면 됨, 0 이 아니면 안 됨, 계정은 알 수 없음

## 4. 테스트 전략 (Linux 에서 전부 돈다)
1. **순수 파서**: ai-cli.md 실측 문구를 고정 문자열로 둔다. 판별 규칙을 바꿀 때 고칠 곳은 여기 하나다
2. **순수 overview**: `rows × Prefs` 표 테스트로 T2.1(예시 그대로: 만료·미설치·무료 → Gemini, 빨강·회색·노랑)·T2.5·점 색 전 조합을 확인한다
3. **가짜 CLI = 실행 파일 경로 주입 + 가짜 스크립트**(권장): `discover` 가 폴더 목록을 인자로 받는다. 테스트는 임시 폴더에 `claude`·`codex`·`agy` 스크립트를 쓴다. `#!/bin/sh` 는 정해진 stdout·종료 코드·sleep 을 내고, 받은 `"$@"` 와 키 env 값의 **유무만** 파일에 적는다. 쓰기 도우미는 `platform` 의 `#[cfg(test)] write_fake_cli`(Windows 는 `.cmd` 판, 단계 7)에 둔다. 다른 모듈에 cfg 를 두지 않기 위해서다. 이것으로 T2.4(10초 무응답 → 그 행만 확인 실패. 테스트용으로 마감 시각을 인자로 받아 1초로 줄임)·미설치·조합을 끝까지 확인한다
   - 트레이트 대역(FakeProvider)은 F2 에 쓰지 않는다. 실행 경로를 건너뛰어 T2.4·명령줄 검사를 못 하기 때문이다. F5 jobs 테스트에서 도입한다
4. **키 원문 검사(T2.3)**: 표식 키 `sk-test-SENTINEL-…9f3a` 를 저장한 뒤 네 곳을 본다
   - (a) `settings.json` 바이트에 표식이 없다
   - (b) 등록부에 오른 뒤 `format_line` 결과에 없고 `…9f3a` 만 남는다. ai·settings 코드는 키 값을 로그 인자로 넘기지 않는다(리뷰 항목)
   - (c) `settings_get`·`settings_save_key` 반환 DTO 를 `serde_json::to_string` 한 결과에 없다. DTO 에 원문을 담을 필드가 아예 없다(`key_last4: Option<String>`)
   - (d) 가짜 CLI 가 기록한 argv 에 없다. API 키 방식 실행 때만 env 에 있다(F6 용 exec 테스트)
5. **자격 증명 대역**: `platform/other.rs` 의 메모리 맵이 곧 Linux 대역이다(trait 추가 없음, D4 유지). 쓰기 실패 주입은 `#[cfg(test)]` 플래그로 E_KEYSTORE·인증 방식 유지를 확인한다. Windows CI 테스트는 대상 이름 접두 `popeditor-test-<난수>:` 를 쓰고 끝에서 지운다
6. 화면: Vitest + ipc 모의로 T2.6(키 없으면 API 키 선택 비활성)·키 즉시 검증·E_SAVE 원복을 확인한다

## 5. 새 크레이트 — 가장 단순한 안 먼저
| 필요 | 1안(권장): 직접 구현 | 2안 크레이트 | 판단 |
|---|---|---|---|
| 실행 파일 찾기 | `env::split_paths(PATH)` × `platform::exe_names` 약 40줄 | `which`(MIT) [추정 라이선스] | 규칙이 "PATH 다음 알려진 폴더"로 고정되고 테스트에 폴더 주입이 필요하다. 직접 구현 |
| 자격 증명 | 이미 의존인 `windows-sys` 에 기능 `Win32_Security_Credentials` 추가. Cred* 3개 FFI 약 100줄 | `keyring`(MIT/Apache-2.0 [추정]). v3→v4 구조 개편 여부·Linux 백엔드 기능 플래그 [모름] | 새 의존 0, Linux 대역을 마음대로 고를 수 있다. 직접 구현. FFI unsafe 는 리뷰 필수 |
| 타임아웃·kill | std 스레드 + `try_wait` 폴링(50ms) + Windows `taskkill /T /F /PID` · Unix 프로세스 그룹 + `kill` | Job Object(windows-sys 기능 추가)·tokio process | F2 는 폴링으로 충분하다. 취소 1초(F6)·남은 프로세스 0개가 Windows 에서 안 되면 Job Object 로 바꾼다(도입 조건) |
| 시각 파싱 | `chrono`(이미 의존) | — | 그대로 쓴다 |

## 6. 명령·ipc·화면
- 백엔드 명령(안 A, `settings_<동사>`, 반환 `Result<T, AppError>`). 확인을 기다리는 명령은 async + `spawn_blocking`
  - `settings_get` → `AiOverview{rows, order, badge, default}`(첫 확인이 진행 중이면 끝날 때까지 기다림)
  - `settings_recheck`
  - `settings_set_order(order)` · `settings_set_auth(id, mode)`(키 없음 → E_FORMAT 계열 거부)
  - `settings_save_key(id, key)` · `settings_delete_key(id)`(API 키 방식이었으면 계정 로그인으로 되돌림)
- 오류: `ErrorCode::Keystore`(E_KEYSTORE)를 추가하고, `shared/messages.ko.json` 에 E_KEYSTORE·제공자별 설치/로그인 안내 문구를 넣는다
- ipc: `ipc/settings.ts` 묶음 `settings.get·recheck·setOrder·setAuth·saveKey·removeKey` + DTO 타입, `index.ts` export
- 화면 `features/settings/`
  - `index.ts`(SettingsDialog·ConnBadge export)
  - `SettingsDialog.tsx`(#settings 표·다시 확인·닫기)
  - `ProviderRow.tsx`(행·우선순위·인증·키 입력/삭제)
  - `useAiOverview.ts`(불러오기·낙관 갱신·실패 원복)
  - `keyInput.ts`(1~512·공백 즉시 검증)
  - `ConnBadge.tsx`(점 색은 백엔드 enum 을 받아 표시만)
- shell 은 StatusBar 에 ConnBadge 를 넣고, 사이드바 설정·배지 클릭으로 모달을 연다(features/settings index 로만)
- V3(제공자 추가) 수정 파일: `ai/<id>.rs`·`ai/mod.rs` 표 1줄·messages 안내 문구. 모듈 2개라 baseline 목표와 같다

## 7. 구현 발주 순서 (1건 = 완료 기준 1개, 파일 5개 이하)
1. redact 등록부: `redact.rs`·`logging.rs`. 등록한 키가 로그 한 줄에서 끝 4자리 외 가려진다 (T2.3-b)
2. platform 파일 분리+프로세스: `platform/mod.rs`·`windows.rs`·`other.rs`. 무동작 이동 + `exe_names`·`known_bin_dirs`·`prepare_child`·`kill_tree`·`write_fake_cli`(test). Linux 에서 자식+손자 sh 를 kill_tree 하면 남은 프로세스 0 (T2.4 기반)
3. platform 자격 증명: `platform/windows_cred.rs`·`other.rs`·`mod.rs`·`Cargo.toml`. 쓰기→읽기→삭제 왕복, 실패 주입 (T2.3·E_KEYSTORE 기반)
4. ai 계약+파서: `ai/mod.rs`·`provider.rs`·`claude.rs`·`codex.rs`·`agy.rs`. 실측 문구 고정본으로 Login·Plan 판별 표 통과 (T2.1 파서)
5. ai 실행: `ai/discover.rs`·`exec.rs`(+mod.rs 1줄). 가짜 CLI 로 탐색 순서·출력 수집·마감 초과 kill·키 env 넣기/빼기·argv 무키 (T2.4·T2.3-d)
6. ai 상태+표시: `ai/status.rs`·`overview.rs`. 가짜 CLI 조합 → 3행·기본 제공자·점 색, 한 CLI 무응답 → 그 행만 확인 실패 (T2.1·T2.4·T2.5)
7. ai 키: `ai/keys.rs`·`error.rs`·`shared/messages.ko.json`. 형식 E_FORMAT·저장 실패 E_KEYSTORE·끝 4자리·등록부 등록 (T2.6 백엔드)
8. settings 저장: `settings/store.rs`·`settings/mod.rs`(타입만). 우선순위·인증 방식 저장→새 Store 로 다시 읽기 동일, 쓰기 실패 E_SAVE, 정규화 (T2.2)
9. settings 명령+boot: `settings/mod.rs`·`lib.rs`. 6개 명령 등록·시작 때 백그라운드 확인·키 삭제 시 계정 로그인 복귀·DTO 직렬화에 표식 키 없음 (T2.3-a·c, T2.6)
10. ipc: `ipc/settings.ts`·`index.ts`·`ipc.test.ts`. 명령 이름·인자·실패 로그 (규약)
11. 설정 모달: `features/settings/index.ts`·`SettingsDialog.tsx`·`ProviderRow.tsx`·`useAiOverview.ts`·`keyInput.ts`(+테스트 1). 3행 표시·키 없으면 API 키 비활성·E_SAVE 원복 (T2.6 화면). 테스트 파일까지 6개라 넘치면 keyInput 을 12로 옮긴다
12. 배지+shell: `features/settings/ConnBadge.tsx`·`StatusBar.tsx`·`AppFrame.tsx`·테스트. 배지 문구·점 색·클릭으로 모달 (T2.1·T2.5 표시)
- 선행(메인): baseline D3·structure.md 의 settings 의존 갱신, `ai`·`settings` 모듈 안내 초안 요청(baseline L107 — 폴더를 만들기 전 architect 초안)
- 병렬 가능: 1 ∥ 2 ∥ 4 · 3 은 2 뒤(mod.rs 공유) · 5 는 2·4 뒤 · 10 은 9 의 DTO 확정 뒤

## 8. 열린 질문 (권장안 먼저)
1. 설정 소유: **A settings 모듈 + `settings_*` 명령(권장)** / B ai 가 소유 + `ai_*` 명령·별도 파일
2. 계정 로그인 방식으로 실행할 때 사용자 셸에 이미 있는 `ANTHROPIC_API_KEY` 등을 **빼고 실행(권장, 인증 방식 표시와 실제가 일치)** / 그대로 상속
3. 첫 상태 확인(최대 10초) 동안 배지: **`AI: 확인 중` 표시(권장, 새 문구라 명세 추가)** / 빈 배지 / `AI: 없음`으로 두었다가 갱신
4. 비Windows 키 저장: **프로세스 메모리 대역(권장, 대상 OS 는 Windows. 개발 실행에서 재시작하면 사라짐)** / Linux secret-service 연동(새 크레이트)
5. agy 종료 코드 0 이 아닐 때: **로그인 "안 됨"(권장, 단계 7 실측 때 재판정)** / "확인 실패"
6. Windows 코드 컴파일 확인: **발주 2·3 완료 기준에 `cargo check --target x86_64-pc-windows-msvc` 를 넣는다(권장, Linux 통과 여부는 [모름] → runner 로 먼저 시험)** / CI(단계 7)까지 미룸
