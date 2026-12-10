# app/src-tauri/src/ai — AI 연결 (인프라층)
역할: 연결 8종 표·고정 모델 카탈로그, claude·codex·agy CLI 찾기·실행·상태 판별·실행 인자·모델·강도·응답 분류·키 정책. 단계 5.5 에서 HTTPS 직접 호출(`ai/http/`)·로그인(`ai/auth/`)이 이 안에 들어온다. 연결 추가·CLI 출력/옵션·회사 API 변화 때 수정된다
설계: docs/design/connect.md(V-1~V-10, 단계 5.5 확정) · docs/design/ai-cli.md(C10 실측·지우는 env 목록) · baseline D3·D4·D6-1·D7 · spec F2·F5·F6·F7·F12 · 발주 분할 docs/nav-drafts/s55-structure.md §6
공개 진입점(`mod.rs` 의 pub(crate)만): `conn`(CONNS·Conn·Group·Transport) · `catalog`(models·valid_id·ModelEntry) · `PROVIDERS` · `Provider` 트레이트·Login·Plan·RunRequest·RunErrorKind · `StatusCache`·`StatusRow` · `overview`(AuthKind·Badge·Dot·usable·Unusable) · `keys`(validate·last4·save·load·status·delete·any_locked·start_once·unlock) · `run`(RunInput·RunError·Cause) · `model`(Effort·Catalog·catalog·ModelChoice·validate·normalize·args)
의존
- 들어오는 것: settings(F2·F12)·jobs(F5~F7)·boot(`keys::start_once`)
- 나가는 것: platform(프로세스·kill_tree·자격 증명·알려진 폴더), redact(등록부), error, chrono · 단계 5.5: render(`image_fit`)·reqwest
- 금지: storage·tauri 명령·`#[cfg]`(OS 분기는 platform 만, `cfg(test)` 는 허용) · 네트워크는 이 모듈 안에서만, 호스트는 `conn.rs` 허용 목록만(connect.md V-1)

| 파일 | 역할 |
|---|---|
| mod.rs | 재수출 + `PROVIDERS`(CLI 3종 id·표시 이름·명령·키 env·이미지 입력 — conn 표의 image_input 과 겹침, P4 이후 정리) |
| conn.rs | 연결 8종 표(id·묶음 Sub/Key/Free·전송 Cli/Http·문구 키 `L_CONN_<ID>`·이미지 입력·키링 target·허용 호스트). 표 순서 = 기본 순서, 구독 우선순위 claude→chatgpt→codex→agy. anthropic·openai target 은 옛 `popeditor:claude`·`popeditor:codex` 재사용(V-4) |
| catalog.rs · catalog.json | 연결별 고정 모델(id·짧은 이름·지원 강도), `include_str!` 후 첫 사용 때 한 번 검사(연결 키 8종 일치·ID 1~128자 `[A-Za-z0-9._:/-]`·중복·모르는 칸 거부, 깨지면 panic — 테스트가 먼저 잡음) |
| provider.rs | 트레이트(상태: `status_args`·`parse_status(out, now)` / 실행: `run_args`·`extract_payload`·`classify`, 모두 순수)·`classify_failure`(한도 → 인증 → E_CLI, detail 은 등록부 가림 후 200자) |
| claude.rs · codex.rs · agy.rs | 상태·실행 인자·봉투 해제·문구 분류(추정 문구는 `[추정 — 단계 7]`). claude `model_args`(`--model <전체 ID>`·`--effort`) |
| model.rs | CLI 연결의 모델·강도는 catalog.json 에서 읽음(강도 = 목록 모든 모델이 지원하는 값)·`validate`(저장·요청 경계, E_FORMAT{field})·`normalize`·`args`. ModelChoice 는 `&'static str`·열거형만 |
| discover.rs · workdir.rs | PATH 다음 알려진 폴더 탐색 / 임시 작업 폴더(난수 이름·Drop 삭제) |
| exec.rs · exec_tests.rs | 절대 경로 실행·args `Vec<OsString>`(앱이 만든 값만)·상속 env 에서 `KNOWN_KEY_ENVS` 17개 항상 제거 후 주입, `CLAUDE_CODE_OAUTH_TOKEN` 은 유지·출력 64KiB(run 은 1MiB)·마감 초과·취소 → kill_tree |
| run.rs · run_tests.rs | 실행 계약(`RunInput.choice` → `model::args` 를 run_args 앞에, claude `--add-dir` 는 맨 끝)·원인 분류(KeyRead 포함)·`RunError`·`run finished` 한 줄 |
| status.rs · status_tests.rs | CLI 3행 병렬 확인(행당 10초 + KILL_GRACE)·single-flight 캐시·재확인 최소 3초 |
| overview.rs | `usable` = 설치·확인 실패 아님·(로그인(Claude 무료 계정 제외) 또는 API 키 방식+읽을 수 있는 키), 아니면 `Unusable` / 기본 제공자·점 색·배지(순수) — 단계 5.5 P4 에서 상태 9종으로 바뀜 |
| keys.rs | id 검사·1~512자·공백/제어 문자 불가·끝 4자리·target `popeditor:<id>`·`save`·`load` 마다 redact 등록·`start_once` |
규칙
- 프롬프트·사용자 문자열은 stdin, argv 는 앱이 만든 값만(고정 옵션·카탈로그 모델·강도·작업 폴더·한 줄 스키마·첨부 복사본). 키 원문은 env 또는 HTTPS 요청 헤더로만
- 계정 로그인 방식이면 키 env 를 빼고 실행. 권한 우회 플래그 금지(테스트로 고정). 사용자 CLI 설정 파일은 고치지 않는다(모델·강도는 인자로만)
- 판별은 종료 코드만으로 하지 않는다. 한도 문구가 인증 문구보다 먼저, 인증은 API 키면 Key·계정이면 Login
- 실패 로그(D6-1): exec 실패 줄·`run finished` 실패는 DEBUG, 종단 기록은 jobs 한 줄 · status 행은 WARN+사유. 로그 target `ai`, 인자·출력 원문 금지
테스트: `cargo test -p popeditor ai::` — 연결 표·카탈로그 규칙·분류 표·봉투 해제·권한 우회 없음·가짜 CLI·무응답·취소·argv 무키·무프롬프트·모델·강도 인자 순서·env 제거
