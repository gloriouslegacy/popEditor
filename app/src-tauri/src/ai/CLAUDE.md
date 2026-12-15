# app/src-tauri/src/ai — AI 연결 (인프라층)
역할: 연결 7종 표·고정 모델 카탈로그·조회 모델 등록부·상태 판정, claude·codex·agy CLI 찾기·실행·상태 확인·실행 인자·모델·강도·응답 분류·키 정책, HTTP 연결 실행 분기, 링크 허용 목록. HTTPS 직접 호출은 `ai/http/`, 로그인은 `ai/auth/`, 사용량 조회(F13)는 `ai/usage/`. 연결 추가·CLI 출력/옵션·회사 API 변화 때 수정된다. ChatGPT 요금제는 Codex CLI 로만(F12 첫 줄, 2026-12-15 사용자 확정)
설계: docs/design/connect.md(V-1~V-10, 단계 5.5 확정, V-9 첫 줄 등록부 방식 메인 결정 2026-12-15) · docs/design/ai-cli.md(C10 실측·지우는 env 목록·실행 격리) · baseline D3·D4·D6-1·D7 · spec F2·F5·F6·F7·F12·F13 · 발주 분할 docs/nav-drafts/s55-structure.md §6 · 제거 기록 docs/nav-drafts/s55-chatgpt-removal.md
공개 진입점(`mod.rs` 의 pub(crate)만): `conn`(CONNS·Conn·Group·Transport·short_name) · `catalog`(models·valid_id·ModelEntry) · `fetched`(ids·put·refresh·RefreshFail) · `PROVIDERS` · `Provider` 트레이트·Login·Plan·RunRequest·RunErrorKind · `StatusCache`·`StatusRow` · `overview`(Badge·Dot·usable(row)·overview(rows, order)·Unusable, board·Board·Inputs·Lamp·SubState) · `keys`(validate·last4·save·save_login·load·status·delete·any_locked·start_once·unlock) · `run`(RunInput·Attachment·ImageExt(`inline`·`as_str`)·RunError·Cause·`runnable(id)`) · `model`(Effort·Catalog·catalog·ModelChoice·validate·normalize·args) · `links::resolve` · `auth`(settings 명령 경계도 씀)·`http`·`usage`(안내 파일은 각 폴더의 CLAUDE.md)
의존
- 들어오는 것: settings(F2·F12·F13)·jobs(F5~F7)·boot(`keys::start_once`)
- 나가는 것: platform(프로세스·kill_tree·자격 증명·알려진 폴더·open_url), redact(등록부), error, chrono, popeditor_core::limits · 단계 5.5: render(`image_fit`)·reqwest·rustls·tokio(`ai/http/` 만)
- 금지: storage·tauri 명령·`#[cfg]`(OS 분기는 platform 만, `cfg(test)` 는 허용) · 네트워크는 이 모듈 안에서만, 호스트는 `conn.rs` 허용 목록만(connect.md V-1, 예외: Codex 사용량 조회의 정확한 주소 하나 — `ai/usage/`)
| 파일 | 역할 |
|---|---|
| mod.rs | 재수출 + `PROVIDERS`(CLI 3종 id·표시 이름·명령·키 env(exec 가 지우는 목록에 씀)·이미지 입력 — conn 표의 image_input 과 겹침, 정리 대상) |
| conn.rs | 연결 7종 표(id·묶음 Sub/Key/Free·전송 Cli/Http·문구 키 `L_CONN_<ID>`(_FULL)·이미지 입력·키링 target·허용 호스트)·`short_name(id)`(연결 짧은 이름 단일 원천). 표 순서 = 기본 순서, 구독 우선순위 claude→codex→agy. anthropic·openai target 은 옛 `popeditor:claude`·`popeditor:codex` 재사용(V-4). 구독은 모두 CLI, HTTP 는 키 3종·OpenRouter |
| catalog.rs · catalog.json | 연결별 고정 모델(id·짧은 이름·지원 강도), `include_str!` 후 첫 사용 때 한 번 검사(연결 키 7종 일치·ID 1~128자 `[A-Za-z0-9._:/-]`·중복·모르는 칸 거부, 깨지면 panic — 테스트가 먼저 잡음) |
| fetched.rs · fetched_tests.rs | 조회 모델 등록부(HTTP 연결만, 같은 문자열은 한 번만 'static 고정, 연결별·전체 개수 상한, 운영 Mutex·테스트 thread_local) · 거르기: `valid_id`·`-` 시작·중복 제거·이름순 + anthropic `claude-`·openai `gpt-`/`o`+숫자에 제외 단어 8개·google `gemini-` + 경로 문자·openrouter 고정 무료 목록 교집합 · `refresh(id, cancel)`: 키 없음·잠김·KeyRead·CLI·모르는 id 는 요청 0회, 실패면 등록부 그대로. 로그는 개수만 |
| provider.rs | 트레이트(상태: `status_args`·`parse_status(out, now)` / 실행: `run_args`·`extract_payload`·`classify(out)`, 모두 순수)·`classify_failure`(한도 → 인증(늘 Login) → E_CLI, detail 은 등록부 가림 후 200자) |
| claude.rs · codex.rs · agy.rs | 상태·실행 인자(격리: claude `--no-session-persistence --safe-mode --tools Read --permission-mode dontAsk`, codex `--ephemeral -s read-only`)·봉투 해제·문구 분류 `PHRASES`(추정 문구는 `[추정 — 단계 7]`). claude `model_args`(`--model <전체 ID>`·`--effort`). '구독이 아닌 방식' 판별은 아직 없음(호출자가 `Inputs.non_sub` 로 넘김) |
| model.rs | 연결 7종 모델·강도는 catalog.json 에서 읽음(강도 = 목록 모든 모델이 지원하는 값, 조회 모델 강도는 HTTP 강도 전송 발주로 미룸)·`validate`(저장·요청 경계, E_FORMAT{field})·`normalize`·`args`. 찾기는 고정 목록 다음 등록부(HTTP 만, CLI 는 카탈로그만). ModelChoice 는 `&'static str`·열거형만 |
| discover.rs · workdir.rs | PATH 다음 알려진 폴더 탐색 / 임시 작업 폴더(난수 이름·Drop 삭제) |
| exec.rs · exec_tests.rs | 절대 경로 실행·`base_command(program, cwd)`(auth 와 공유)·args `Vec<OsString>`(앱이 만든 값만)·상속 env 에서 `KNOWN_KEY_ENVS` 17개·PROVIDERS 키 env 항상 제거, `CLAUDE_CODE_OAUTH_TOKEN` 은 유지·출력 64KiB(run 은 1MiB)·마감 초과·취소 → kill_tree |
| run.rs · run_tests.rs | 실행 계약: 전송 Http 면 `http::run`(방언 확인 → 키 읽기 → 이미지 조각 → 요청), Cli 면 `RunInput.choice` → `model::args` 를 run_args 앞에(claude `--add-dir` 맨 끝, 키 env 없음)·원인 분류(`Cause` 에 KeyRead·Network·Busy·FileSize{file, limit_mb}·ImagePixels{file, max_pixels}·FileBroken{file}, 파일 원인 params 에 provider 없음)·`ImageExt::inline`(SVG 만 거짓, http·jobs 공용)·`RunError{provider = short_name}`·`run finished` 한 줄·`runnable(id)`(jobs 실행 대상 단일 원천, HTTP 연결은 모두 방언 있음 — ai/http 테스트가 고정) · 테스트 주입 `run_with(input, locate, &Http)` |
| links.rs | `resolve(target, login_url)`: 고정 이름(`source`·`install:claude`·`install:agy`, `install:codex` 는 [모름] → 거부)·`usage:<키 연결>`·`login:<연결>` → https·허용 호스트 정확히 일치·보이는 ASCII·`linkUrlMaxBytes` 이하만. codex 로그인 호스트는 `auth.openai.com` 만([추정, P30]). `usage`(옛 ChatGPT 사용량)·`login:chatgpt` 는 거부 |
| status.rs · status_tests.rs | CLI 3행 병렬 확인(행당 10초 + KILL_GRACE)·single-flight 캐시·`refresh`(재확인 최소 3초)·`refresh_now`(캐시·도는 확인을 쓰지 않음, 로그인·로그아웃 뒤) |
| overview.rs · overview_tests.rs | 옛 행 `usable(row)`·`overview(rows, order)`·`Unusable`·`Dot`(settings 화면 옛 3행, 화면 발주 뒤 지움) + `board(&Inputs) -> Board`: 상태 9종 `SubState`·점 `Lamp`·자동 대상(우선순위상 첫 Connected, 앞 순위가 Checking 이면 확인 중)·`badge()` 구독 3점·`retry_target`(D3) |
| keys.rs · keys_tests.rs | id 검사(키 연결만)·1~512자·공백/제어 문자 불가·끝 4자리·target 은 conn 표(조립은 `target()` 한 곳)·`save` 는 API 키 연결만·`save_login` 은 Free 묶음 로그인 키(openrouter)만, 형식 위반은 E_LOGIN·저장 전 redact 등록·save·load 마다 redact 등록·any_locked·register_all 은 키링 항목 4개(표에서 파생). 옛 ChatGPT 갱신 토큰 항목은 읽지도 지우지도 않음 |
규칙
- 프롬프트·사용자 문자열은 stdin(HTTP 는 요청 본문), argv 는 앱이 만든 값만(고정 옵션·카탈로그 모델·강도·작업 폴더·한 줄 스키마·첨부 복사본). 서버가 준 모델 ID 는 argv 로 가지 않는다. 키 원문은 env 또는 HTTPS 요청 헤더로만
- CLI 는 키 env 없이 실행(계정 로그인). 권한 우회 플래그 금지(테스트로 고정). 사용자 CLI 설정·로그인 파일은 고치지 않는다(모델·강도는 인자로만). CLI 가 저장한 토큰은 읽지 않는다 — 예외는 Codex 사용량 조회뿐(`ai/usage/`, 2026-12-14 사용자 확정). Claude 토큰은 어디서도 읽지 않는다
- 판별은 종료 코드만으로 하지 않는다. 한도 문구가 인증 문구보다 먼저, CLI 인증 문구는 Login(Key 는 HTTP 키 연결 몫)
- 실패 로그(D6-1): exec 실패 줄·`run finished` 실패는 DEBUG, 종단 기록은 jobs 한 줄 · status 행은 WARN+사유. 로그 target `ai`, 인자·출력 원문 금지
테스트: `cargo test -p popeditor ai::` — 연결 표·카탈로그·등록부 거르기(T12.6·T12.26)·상태 9종·재시도 대상·분류 표·봉투 해제·권한 우회 없음·가짜 CLI·취소·argv 무키·모델·강도 인자 순서·env 제거 · `ai::http` 가짜 HTTP 서버 · `ai::auth`·`ai::usage` 가짜 CLI
