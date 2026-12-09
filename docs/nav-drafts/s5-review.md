# 단계 5 끝 구조 점검 (초안, architect 2026-12-10)

> 근거: docs/structure.md · docs/design/baseline.md D2·D3·D4·D5·D7 · docs/nav-drafts/s5-structure.md · s4-review.md · docs/roadmap.md 단계 5·5.5 · 모듈 안내 파일 16개(src-tauri·jobs·projects·ai·settings·core / domain·canvas·ipc·ui·features·editor·generate·projects·home·settings) · 코드(줄 수 `wc -l`, 의존·함수 길이 스크래치 스크립트, 일부 Read·grep) · `git log -n 400`
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드는 고치지 않았다. "코드/전체" = Rust 인라인 테스트 앞 줄 / 전체 줄.
> 이미 아는 사소 항목(Note)은 §3 표에서 `(기존)` 으로 구분한다.

## 0. 결론 (먼저 읽을 것)
- **의존 방향 위반 0건**(백엔드·화면) [실측 §2]. s5 구조안의 새 가로 의존 0·새 모듈 0도 지켜졌다. ai 는 지금 storage·tauri 를 import 하지 않는다 [실측].
- **단계 5.5 전 필수 4건은 모두 "설계 결정"이다. 코드 분할은 없다**(V-1~V-4). ① ai 안내 파일·baseline D7 이 "HTTP 금지·CLI 만"이라고 적고 있어 문서끼리 충돌한다. ② 제공자 = 설치된 CLI 라는 가정이 ai·settings·화면 세 모듈에 박혀 있다. ③ settings.json `auth` 값 확장은 되돌리기 어렵다. ④ OAuth 토큰이 지금 키 정책(512자)과 Windows 자격 증명 한도(2560바이트)에 들어가지 않을 수 있다. 네 건 모두 5.5 ADR 하나에 담으면 된다.
- 코드 쪽에서 5.5 첫 발주를 막을 것은 `jobs/commands.rs` 344/347(V-5)와 `settings/commands.rs`·`lib.rs run` 성장(V-6)이다. 각각 발주 1건으로 분할할 수 있다.
- 읽은 안내 파일 16개 중 **14개가 낡았다**(ai·features 는 한 줄 수준, settings 백엔드·ui 는 낡은 줄 없음 — §7). 5.5 가 손대는 src-tauri·ai·settings(백엔드·화면)·jobs 는 5.5 발주 전에 고쳐야 한다.

## 1. 줄 수 실측 [실측 `wc -l` + 스크래치 스크립트]
| 파일 | 코드/전체 | 상한 | 상태 | 5.5 가 손대나 |
|---|---|---|---|---|
| src-tauri/src/jobs/commands.rs | 344/347 | 350 | **3줄 남음** | 예 — `auth_override`(L306)·제공자 id 검사(L238) |
| src-tauri/src/projects/store.rs | 337/340 | 350 | 10줄 남음 | 아니오 |
| src-tauri/src/settings/commands.rs | 289/292 | 350 | 여유 61 | **예** — 로그인·OAuth·OpenRouter 명령 |
| src-tauri/src/settings/commands_tests.rs | 471 | 500 | 29줄 남음 | 예 |
| src-tauri/src/ai/status.rs | 247/463 | 350 | 인라인 테스트로 전체 초과(L-9 기존) | 예 — CLI 없는 제공자 상태 |
| src-tauri/src/ai/overview.rs | 120/272 | 350 | — | 예 — usable 규칙 |
| src-tauri/src/lib.rs | 255 | 350 | `run` 110줄(함수 50) | 예 — 명령·상태 등록 |
| src-tauri/src/jobs/lifecycle.rs | 263/266 | 350 | s5 예측 ~200 보다 큼 | 아니오 [추정] |
| src-tauri/src/jobs/generate_tests.rs · projects/edit_tests.rs | 500 · 494 | 500 | 닿음 (기존) | 아니오 |
| features/settings/ProviderRow.tsx · Settings.module.css · SettingsDialog.test.tsx | 281 · 214 · 449 | 350·300·500 | — | **예** — 연결 카드·로그인 버튼 |
| features/editor/EditorScreen.tsx | 240 | 350 | `EditorBody` 94줄(컴포넌트 80) | 아니오 |
| features/editor/Stage.tsx | 165 | 350 | `Stage` 92줄(컴포넌트 80) | 아니오 |
| crates/core/src/validate_design.rs | 145/369 | 350 | `validate_design` 87줄, s4 S5 미실행 | 아니오 |

함수 길이 [실측 근사 스크립트, 테스트 제외]: `lib.rs:39 run` 110(s4 때 101) · `validate_design.rs:21` 87(s4 때 76) · `Stage.tsx:47 Stage` 92 · `EditorScreen.tsx:122 EditorBody` 94 · `PresetsScreen.tsx:10 usePresets` 55 · `settings/commands.rs:231 build` 51 · `jobs/edit.rs:54 edit` 51. (ai/provider.rs 트레이트 메서드는 본문 없는 선언이라 오탐)

변경 빈도 상위 ∩ 크기 상위 [실측 `git log -n 400`]: lib.rs(30회) · jobs/commands.rs(12회, 347) · settings/commands.rs(9회, 292) · projects/store.rs(8회, 340) · EditorScreen.tsx(8회) · ProviderRow.tsx(8회, 281) · SettingsDialog.test.tsx(8회, 449). 이 중 5.5 가 다시 건드릴 것은 lib.rs·jobs/commands.rs·settings/commands.rs·ProviderRow·SettingsDialog.test 다.

## 2. 의존 방향 점검 [실측 스크래치 스크립트 `crate::` use / 상대 import]
- 백엔드 간선(인라인·`_tests` 제외): ai→error·platform·redact · assets→error·platform·storage · fonts→error·storage · jobs→ai·assets·error·logging·presets·settings·templates · presets→error·storage · projects→error·storage · settings→ai·error·storage · smoke→error·storage · storage→error · templates→error·storage · update→error · logging→redact. **D3 표와 맞는다**(jobs→logging 은 s4 때 수용). jobs→projects·projects→jobs 0건 = s5 결정 2(화면 중개) 그대로
- 바깥 I/O: tauri 를 쓰는 모듈은 명령 모듈들(jobs·projects·settings·presets·fonts·templates·assets·storage)과 boot·logging·smoke·update. **ai 는 tauri·storage 0건**, `std::fs` 는 workdir·run(작업 폴더)·fake_cli 만, 프로세스는 exec 만 [실측]
- projects 는 쓰기를 `storage::write_atomic` 으로만 하고, rename·read_dir·remove 는 `std::fs` 를 직접 쓴다(store.rs·history.rs·store_fs.rs). D5 "하위 폴더 내용은 모듈이 소유" 범위 안이다. 지적하지 않는다
- 제공자 id 문자열(`"claude"` 등)은 운영 코드 기준 ai 밖에 0건이다 [실측 grep, 테스트·벤치 제외]. jobs 는 `&ai::run::run` 을 주입받는 한 점으로만 실행한다(commands.rs:109·144) [실측]. 이것이 5.5 의 이음매다(§5)
- 화면: shell→features(index)·ipc·ui · features→ipc·ui·domain·canvas·다른 feature index · canvas→domain · ipc→domain · ui→shared JSON. 다른 feature 내부 import 0건 [실측]. feature 간 index 간선: editor→generate(FailPanel·ProviderField·ModelEffortField) · editor/generate→settings(useAiOverview·statusKey) · home→projects(ProjectThumb·useThumbDeps). canvas 의 ipc·@tauri 문자열 2건은 lint 테스트 안 문자열이다(DesignView.test.tsx:169-170)

## 3. 위반·지적 표
심각도: 높음 = 5.5 첫 발주가 막히거나 되돌리기 어려운 결정이 걸림 · 중간 = 5.5 안에서 비용이 생김 · 낮음 = 기록만

| # | 위치 | 규칙 | 심각도 | 비싸지는 변경(시나리오) | 제안 | 5.5 전 필수 |
|---|---|---|---|---|---|---|
| V-1 | src-tauri/src/ai/CLAUDE.md:9 "금지: HTTP 호출(CLI 실행만, 사용자 확정)" · baseline.md D7 "CLI 실행만(2026-12-05 사용자 확정)" · D4 "API 방식 도입 조건: 사용자가 API 방식을 요구" | ADR 과 확정 계획 불일치 | **높음** | 로드맵 5.5(2026-12-10 사용자 확정)는 API 키 직접 호출을 요구하므로 D4 의 도입 조건이 이미 충족됐다. 그런데 첫 HTTP 발주를 받은 implementer 는 ai 안내 파일의 금지 줄과 부딪혀 `conflict` 를 반환한다. 아니면 HTTP 를 settings·jobs 에 두게 되고, 그러면 I/O 경계가 무너진다 | 5.5 ADR(design 새 문서 또는 ai-cli.md 새 절)에 D7 을 "CLI(계정 로그인) + HTTP(API 키·OAuth·OpenRouter)"로 바꾸는 절을 먼저 쓴다. ai 안내 파일 금지 줄은 그 뒤 교체한다. 권장 모양은 §5 | **예** |
| V-2 | ai/mod.rs:24-50 `ProviderSpec{command,…}` · ai/status.rs:29 `StatusRow{installed,login,plan}` · overview.rs `usable`(미설치 먼저) · run.rs:185 `locate(command)` 먼저 · settings/dto.rs:24 `installed·login·plan·keySupported(=key_env)` · features/settings/ProviderRow.tsx:56·90 설치 칸 | V3 축: 새 종류 1개 추가가 3모듈에 걸침 | **높음** | ① OpenRouter(CLI 없음)를 추가하려면 command 가 필수인 spec·상태 확인·usable·run·dto·설정 행을 모두 고쳐야 한다. 3모듈 7파일 이상이다. ② "키 방식 = CLI 대신 직접 호출"인데 claude CLI 가 미설치면 지금은 `notInstalled` 로 사용 불가가 된다. 키만 있으면 쓸 수 있어야 한다는 5.5 요구와 정면으로 어긋난다 | ADR 에서 행 모델을 "제공자 × 연결 방식(cli·apiKey·oauth)"으로 정한다. usable 은 연결 방식별로 따진다(cli = 설치·로그인, apiKey = 키 있음, oauth = 토큰 있음). 화면은 `AiOverview` 만 표시하므로(settings 규칙) dto 모양만 바뀐다. IPC 는 앱 안 계약이라 같은 릴리스에서 같이 바뀌므로 호환 기간이 필요 없다 | **예**(ADR) |
| V-3 | settings/mod.rs:22-28 `AuthMode{Account,ApiKey}` 엄격 serde · store.rs:84-93 역직렬화 실패 → `.corrupt` 이동·기본값 | 되돌리기 어려움(저장 형식) | **높음** | v0.1.0 이 이 형식을 처음 배포한다. 그 뒤 `auth` 값을 하나 더하면(5.5 이후 연결 방식 추가), 이전 판(롤백·옛 설치본)이 새 파일을 읽을 때 **파일 전체를 손상으로 보고 우선순위·모델 설정을 기본값으로 덮는다**. 5.5 는 v0.1.0 범위라 지금 고치면 비용이 거의 없다 | 5.5 ADR 에서 ① `auth` 값 집합을 확정하고 ② 모르는 값은 그 id 만 기본값 + WARN 으로 읽도록 관용 처리한다(파일 전체를 `.corrupt` 로 보내지 않음). 확장 → 쓰기 전환 순서는 D5 그대로. 키링 target 이름(`popeditor:<id>`, keys.rs)에 OAuth 토큰을 더할 때 붙일 이름도 같은 절에서 정한다(되돌리기 어려움 — 바꾸면 사용자가 다시 로그인해야 함) | **예**(ADR) |
| V-4 | ai/keys.rs:11 `MAX_CHARS=512` · platform/windows_cred.rs:39 `CRED_MAX_CREDENTIAL_BLOB_SIZE`(2560바이트 = UTF-16 1280자, 테스트 L154) | I/O 경계 한도 | **높음** | ChatGPT OAuth 토큰 묶음(access·refresh·id JWT)은 1280자를 넘을 수 있다 [추정 — 실제 길이 실측 안 함]. 그러면 Linux 에서는 통과하고 **Windows 에서만** E_KEYSTORE 가 난다. 단계 7 Windows 실측 때에야 드러나 토큰 저장 형식을 다시 설계하게 된다 | ADR 에서 정한다. 권장: refresh 토큰만 키링에 두고 access 는 메모리에만. 분할 저장은 대안. 토큰 정책은 키 정책과 분리한다(`ai/tokens.rs` 가칭, 등록부 redact 등록 포함). keys.rs 의 512자 검사는 API 키 전용으로 그대로 둔다 | **예**(ADR) |
| V-5 | src-tauri/src/jobs/commands.rs 1-347(생성 `accept` + 수정 `EditJobRequest`·`jobs_edit`·`run_edit`·`accept_edit`) | 파일 350 | 중간 | 5.5 가 `authOverride` 값(지금 "apiKey" 만, L306)과 연결 방식 검사를 더하면 첫 발주가 `분할 필요` 로 돌아온다 | S1: 수정 쪽(L52-80 `EditJobRequest`·`EditAccepted`, L118-186 `jobs_edit`·`run_edit`, L232-272 `accept_edit` — 약 130줄)을 `jobs/commands_edit.rs` 로 옮긴다. 테스트는 이미 `commands_edit_tests.rs` 로 나뉘어 있어 경계가 같다. 공개 진입점 불변(mod.rs 재수출) | 권장(5.5 에서 jobs 를 건드리면 필수) |
| V-6 | settings/commands.rs 289 + commands_tests.rs 471 · lib.rs:39 `run` 110줄(변경 빈도 1위) | 파일 350·테스트 500·함수 50 | 중간 | 5.5 명령 3~5개(CLI 로그인 실행·취소, OAuth 시작·취소, OpenRouter 키)와 상태(진행 중 로그인·OAuth 대기)가 settings/commands.rs·테스트·`run` 에 동시에 들어간다. 테스트는 29줄밖에 남지 않았다 | 새 명령은 `settings/login_commands.rs` 에 둔다(`model_commands.rs` 선례). 테스트는 `login_tests.rs`. lib.rs 는 setup 클로저 본문을 `fn setup(app)` 으로 뺀다(s4 L-2 재지적). 명령 목록은 데이터라 그대로 둔다 | 권장(분할 자리는 5.5 구조안에 적으면 충분) |
| V-7 | features/generate/{ProviderField.tsx, ModelEffortField.tsx, generateDraft.ts:36 providerError} ← editor/{ModelChip.tsx:4·82, ChatPane.tsx:5·24} | 데이터·표시 소유(F2 제공자 표시) | 중간 | 5.5 에서 제공자 칸 표시(연결 방식 라벨, OpenRouter 무료 모델)가 바뀌면 generate 폴더를 고치고 editor 테스트(chip·chat)까지 함께 깨진다. providerError 2벌(기존)도 같은 규칙을 두 번 고친다 | ProviderField·ModelEffortField·providerError 를 `features/settings` 로 옮겨 index 로 공개한다(F2 표시 소유자, `statusKey` 와 같은 자리). FailPanel 은 F6 실패 규칙이라 generate 에 둔다. 기계적 이동 발주 1건(파일 ≤5) | 선택 |
| D-1 | 안내 파일 12개(§7) · structure.md:3·17(canvas 누락) | 안내 파일과 코드 불일치 | 중간 | 예: jobs 안내 파일은 "새 흐름은 `generate_<흐름>_tests.rs`"라고 하고 실제는 `edit_tests.rs` 다. editor 안내 파일은 "편집 도구·대화 수정은 다음 단계"라고 한다. 5.5 implementer 가 낡은 공개 진입점 목록을 보고 이미 있는 명령을 다시 만들거나 경계를 잘못 판단한다 | 메인이 §7 목록대로 전체 재작성한다. 5.5 가 손대는 src-tauri·ai·settings(백·화면)·jobs 가 먼저 | **예**(그 4개) |
| L-1 | EditorScreen.tsx:122 `EditorBody` 94줄 · Stage.tsx:47 `Stage` 92줄 | 컴포넌트 80 | 낮음 | 다음 편집기 발주(F9 출력 버튼 등)에서 더 자란다 | 그 발주에서 Dialogs 상태·포인터 처리를 훅으로 뺀다 | 아니오 |
| L-2 | core/validate_design.rs:21 87줄 | 함수 50 · s4 S5 미실행 | 낮음 | 새 요소 속성 검사를 더할 때 | s4 S5 그대로(요소 종류별 함수). F9 범위 검사가 들어올 때 함께 | 아니오 |
| L-3 | projects/store.rs 337/340 | 파일 350 | 낮음 | 다음 projects 기능(F9 출력 기록 등) [추정] | 그때 목록·삭제(L131-290)를 `store_list.rs` 로 | 아니오 |
| L-4 | ai/status.rs 247/463 | D6 인라인 테스트 | 낮음 → 5.5 때 중간 | 5.5 가 상태 확인을 연결 방식별로 바꾼다 | 그 발주에서 테스트를 `status_tests.rs` 로 먼저 뺀다(안내 파일에 이미 적힌 규칙) | 5.5 상태 발주와 같이 |
| (기존) | ReapplyDialog null 경로 · Modal z-index · 경과 초 멈춤 · 안전 여백 배지 겹침 · E_FILE_SIZE 문구 내부 경로 · design.json 4MiB 경계 테스트 · edit_tests 494줄 · KNOWN_KEY_ENVS 이름 · providerError 중복(V-7 에 묶음) · fontSource 3벌(editor·generate·projects — useLayoutDeps 후속) | — | 낮음 | 재확인만: providerError 2벌·fontSource 3벌·edit_tests 494 [실측]. 나머지는 다시 보지 않았다 | 메인 목록 그대로 | 아니오 |

## 4. 변경 축(V)별 "새 종류 하나 추가 시 수정 파일 수"
- V3 제공자(CLI 있음): `ai/<id>.rs`·`ai/mod.rs`(PROVIDERS)·`ai/model.rs`(카탈로그)·`shared/messages.ko.json`(`L_AI_GUIDE_{INSTALL,INSTALL_HELP,LOGIN}_<ID>` 3키, ProviderRow.tsx:22 가 id 로 조합) [+ Windows 설치 폴더면 platform] = ai 1모듈 + 공유 데이터. 목표 충족 [실측]
- **V3' 제공자(CLI 없음, 5.5 OpenRouter)**: ai 5파일(provider·mod·status·overview·run) + settings/dto.rs + features/settings/ProviderRow.tsx = **3모듈** → V-2
- **연결 방식 1종 추가(5.5 OAuth)**: ai(overview `AuthKind`·run 분기·토큰) · settings(mod `AuthMode` 저장 형식·dto·commands set_auth) · jobs(commands `auth_override`) · ipc/settings.ts `AuthMode` · features/settings(ProviderRow select) [+ generate FailPanel "API 키로" 버튼 의미] = **5모듈**. 새 기능이라 피할 수 없는 부분이 많다. 다만 V-3(저장 형식)과 V-2(usable)는 한 번 정해 두면 다음 방식 추가 때 ai·settings 2모듈로 줄어든다 [제안]
- V2 입력 종류·V4 템플릿·V5 Mac: s4-review §8 과 같다(이번 단계 변경 없음) [실측 git log — assets·templates·platform 구조 변경 커밋 없음]
- V1 출력 형식: export 모듈 없음 [모름 — 단계 6]

## 5. 단계 5.5 관점 — ai 에 HTTP·OAuth 가 들어올 자리 [제안]
이음매 [실측]: jobs → `ai::run::run(&RunInput) -> Result<String, RunError>` 주입 한 점, settings → `ai::{overview, keys, StatusCache, model, PROVIDERS}`. `RunInput` 은 이미 `auth`·`choice`·`deadline`·`cancel` 을 갖고 있고, 결과는 정규화 전 payload 문자열이다. 그래서 jobs 의 생성·수정 흐름(attempts·apply_ops)은 연결 방식과 무관하다.

**안 A(권장) — ai 안에서 연결 방식으로 나눈다**
- `run_with` 가 `input.auth` 로 분기한다. cli = 지금 경로 그대로. apiKey·oauth = `ai/http.rs`(클라이언트 1곳: 연결·전체 타임아웃, 취소 플래그 확인, 응답 1MiB 상한, 상태 코드 → `Cause`) + 공급자별 요청·응답 변환(`api_anthropic.rs`·`api_openai.rs`·`api_google.rs`·`api_openrouter.rs`, 순수 함수 — 가짜 응답으로 테스트). jobs 시그니처 불변
- OAuth = `ai/oauth.rs`(PKCE·루프백 수신·코드 교환·갱신, 시각은 인자로). 토큰 저장은 V-4 결정대로 platform cred 경유. **브라우저 열기는 platform 새 함수**(`open_url`, cfg 분기 — 지금 없음 [실측 platform/mod.rs]). ai 는 계속 tauri 를 모른다. tauri-plugin-opener 를 쓰려면 화면 capability 를 열지 않고 Rust 에서만 부르는 것을 조건으로 한다
- CLI 로그인 버튼 = `ai::login(id, cancel)`. exec 를 재사용하고, 인자는 고정값(`auth login`·`login`)만 쓰며 권한 우회 플래그는 넣지 않는다. 마감 5분 [제안]. 로그인 명령이 TTY 를 요구하는지는 [모름] — 5.5 사전 실측 항목이다
- settings 는 명령 경계(`login_commands.rs`)만 맡는다. HTTP 는 Rust 에서만 하므로 CSP(connect-src)는 그대로다
- 크레이트: reqwest 가 이미 Cargo.lock 에 있다(updater 경유) [실측 Cargo.lock:3844]. 직접 의존(blocking 또는 async)과 ureq 중 하나를 고를 때 라이선스를 확인한다
- 외부 호출 경계: 타임아웃 = 연결 10초 + 전체 180초/시도(F6 과 같음) · 재시도 = 형식 오류 1회만(attempts 공용), 429·5xx 자동 재시도·자동 전환 없음(F6) · 인증 = 키·토큰을 헤더에만 싣고 메모리 밖에 두지 않으며 redact 등록부에 등록 · 실패 모드 = 네트워크·DNS·TLS·401/403·429·5xx·본문 형식 → `Cause` 확장(E_NETWORK 신설 여부는 spec 질문) · 측정 = 기존 종단 줄에 `transport=http status=<n>` 를 더하고, 상관 ID 는 공급자 응답의 request-id 앞 8자(로그에만)
- 얻는 것: 새 모듈·새 가로 의존 0, jobs·화면 흐름 불변. 포기하는 것: ai 모듈이 커진다(지금 ~2,400줄 + HTTP 어댑터 4개) [추정]. 그래서 ai 안 하위 폴더 `ai/cli/`·`ai/api/` 로 나누는 일을 5.5 구조안에서 같이 정해야 한다
- **대안 B — 새 백엔드 모듈 `api`(ai 와 형제)**: 얻는 것은 CLI 쪽 코드·테스트가 손대지 않은 채 남는다는 점이다. 포기하는 것은 jobs·settings 가 두 모듈을 알아야 한다는 점이다(jobs→api 새 가로 의존 = D3 절 추가). usable·상태 행 판단도 두 곳으로 갈라진다(V-2 가 더 나빠짐) → 비권장
- **대안 C — 화면(webview)에서 fetch**: 키가 화면으로 가서 F2·보안 규칙("키는 CLI 실행 env 로만")을 어기고 CSP 도 완화해야 한다 → 기각

## 6. 단계 5.5 전에 필수 / 권장
1. **5.5 ADR**(architect 별도 발주): V-1 D7 갱신 · V-2 행 모델·usable · V-3 `auth` 값 집합·관용 읽기·키링 target 이름 · V-4 토큰 저장 · §5 배치(안 A, ai 하위 폴더 여부) · 브라우저 열기 자리. 그 전에 spec F2 재작성(로드맵 5.5 "착수 전" 항목) — 순서는 spec F2 → ADR
2. **안내 파일 동기화**(메인): §7 의 src-tauri·ai·settings(백·화면)·jobs 먼저, 나머지는 같은 턴이나 다음 작업 단위
3. 권장: V-5 `jobs/commands_edit.rs` 분할(순수 이동, effort medium 가능) · V-6 lib.rs `fn setup` 추출
4. 선택: V-7 AI 선택 부품 settings 로 이동
5. 손대지 않는 것: §8

## 7. 안내 파일 동기화 (메인이 전체 재작성 — 실제 파일 기준 바꿀 내용)
- **app/src-tauri/CLAUDE.md**: 명령 목록에 `jobs_edit`·`projects_history`·`projects_record_edit`·`projects_undo` 추가 [실측 lib.rs:55·71-73]. 설계 줄에 `docs/nav-drafts/s5-structure.md`·design-format.md F7 추가. (5.5 뒤) ai 금지 줄 "storage·tauri 모름"은 유지하고 HTTP 금지 문구는 ADR 결과로 교체
- **src-tauri/src/jobs/CLAUDE.md**: 제목 "(F5·F6, 이후 F7)" → F5·F6·F7. 역할에 대화 수정 추가. 진입점에 `jobs_edit`. 파일 표에 `edit.rs`(검증→프롬프트→attempts→apply_ops→diff, Edited 이벤트)·`edit_prompt.rs`(+tests)·`attempts.rs`(생성·수정 공용 재요청 루프)·`commands_edit_tests.rs`·`edit_tests.rs`·`lifecycle_tests.rs`·`real_cli_edit_bench.rs`(중앙값 7.9초) 추가. lifecycle 행을 `Slot`·`providers`·`spawn_job`·`finish`(커밋 7e5b12b)로 갱신. 테스트 규칙 "generate_<흐름>_tests.rs" → "흐름별 `<흐름>_tests.rs`". 테스트 줄에 T7.x 추가
- **src-tauri/src/projects/CLAUDE.md**: 제목·역할에 F7 대화 기록·되돌리기 추가. 진입점에 `projects_history`·`record_edit`·`undo`. 파일 표에 `history.rs`(+tests: chat·undo 저장소, 500줄·`.bad`·큰 v 쓰기 건너뜀)·`edit.rs`(+edit_tests: F7-4 쓰기 순서 undo→design→chat→project) 추가. store_fs 행 "meta 1MiB·design 4MiB" → limits `designFileMaxBytes`·`chatFileMaxBytes`. 규칙에 "재적용 = undo 지움"·쓰기 전 바이트 상한 E_FILE_SIZE. 설계 줄에 design-format F7·s5-structure
- **src-tauri/src/ai/CLAUDE.md**: 지금 낡은 줄은 거의 없다 — `exec` 의 env 제거 범위(토큰·엔드포인트·백엔드 전환 변수, OAuth 토큰 제외 — 커밋 0db3e2d)만 반영. 금지 "HTTP 호출"은 5.5 ADR 뒤 교체(V-1)
- **src-tauri/src/settings/CLAUDE.md**: 들어오는 것 "jobs(get 읽기만)" 그대로. 낡은 줄 없음 [실측]. 5.5 때 `login_commands.rs`·연결 방식 반영
- **crates/core/CLAUDE.md**: 설계 "design-format.md(F1~F6)" → F1~F7. 진입점에 `history`(ChatFile·ChatEntry·ChatResult·push_entry 등)·`edit_wire::{parse_ops, WireOps, EditWireError}`·`apply_ops::{apply_ops, OpsApplied}`·`diff::{summarize_diff, DesignChange…}` 추가 [실측 lib.rs:25·32-35]. 파일 표에 `history.rs`·`edit_wire.rs`·`apply_ops.rs`(+apply_ops_tests)·`diff.rs`·`from_ai_tests.rs` 추가. fixtures 목록에 `chat/`·`undo/`·`layout/` 추가, `shared/ai/edit.schema.json` 언급
- **app/src/domain/CLAUDE.md**: "gen 타입 24개" → 32개 [실측 index.ts]. safeArea 행 "(나중)"·"도입은 필요한 화면 발주 때" → 구현됨, `isInSafeArea`·`safeAreaViolations`. 테스트 줄 "앱 크레이트 `limit("…")` 키" 삭제(limit 복사본 없음 — 커밋 eaf4c55 등). 파일 표에 safeArea.test.ts
- **app/src/canvas/CLAUDE.md**: 진입점에 `useFontDeps(source)`·`FontSource` 추가. 파일 표에 `fontDeps.ts`(폰트 목록·layout·주소를 주입받아 `LayoutDeps`, 4곳 공용). DesignView 행에 `<g data-el={id}>`. 들어오는 것에 projects(썸네일)·editor Stage
- **app/src/ipc/CLAUDE.md**: `jobs` 묶음에 `edit`(choice 포함)·edited 이벤트. `projects` 묶음에 `history`·`recordEdit`·`undo`. 테스트 파일 목록 그대로
- **app/src/ui/CLAUDE.md**: 낡은 줄 없음 [실측 파일 목록 일치] — Modal 사용처에 editor EditConfirm 만 더해도 됨
- **app/src/features/CLAUDE.md**: 규칙 "시안 그림은 canvas(DesignView·useLayouts)" 에 `useFontDeps` 추가. 그 밖 그대로
- **features/editor/CLAUDE.md**: 전면 재작성 대상이다. 제목 "단계 4 는 자리만"·역할 "편집 도구·대화 수정은 다음 단계" 삭제. 나가는 것에 generate(index: FailPanel·ProviderField·ModelEffortField)·settings(index: useAiOverview·statusKey)·canvas `useFontDeps`. 파일 표: EditorScreen(배치·Workspace·EditorBody·Dialogs)·useProject·ReapplyDialog·useEditor·editorState·fieldRules·fitHeight·geometry·Stage(+css)·PropsPanel·LayersList(+Panels.css)·ChatColumn·ChatPane·EditProgress·ModelChip(+Chat.css)·useEditJob·summary·EditConfirm·useAutosave(세대 번호·`run(action)`)·SaveStatus·SaveTemplateDialog. `useLayoutDeps.ts` 행 삭제. useAutosave 의 "늦은 응답이 덮을 수 있음" 문구 삭제(커밋 183bc5a). 테스트 줄에 chat·undo·editJob·chip·props·stage·state 와 T7.x·T8.x
- **features/generate/CLAUDE.md**: 진입점 "`GenerateScreen`" → + `FailPanel`·`ProviderField`(`allowAuto`)·`ModelEffortField`. 들어오는 것에 editor. 나가는 것 canvas 에 `useFontDeps`. `useLayoutDeps.ts` 행 삭제(커밋 f15edd7). (V-7 을 하면 ProviderField·ModelEffortField 행이 settings 로 옮겨감)
- **features/projects/CLAUDE.md**: 진입점에 `ProjectThumb`·`useThumbDeps`(home 이 씀). 들어오는 것에 home. 나가는 것 "canvas(DesignView·useLayouts, 썸네일을 그릴 때)" → canvas(DesignView·useFontDeps·useLayouts). 파일 표에 `ProjectThumb.tsx`(한 번에 하나씩 열기, 손상은 아이콘, 늦은 응답 무시)
- **features/home/CLAUDE.md**: 나가는 것에 projects(index: ProjectThumb·useThumbDeps). RecentProjects 행에 썸네일
- **features/settings/CLAUDE.md**: 들어오는 것 "shell·generate(index)" → + editor(useAiOverview·statusKey)
- **docs/structure.md**(안내 파일은 아니지만 같은 성격): L3 화면 의존 방향에 canvas 추가(`shell → features → (ipc, ui, canvas, domain)` — baseline D2 와 같게). L17 features 의존에 canvas. projects 줄에 "F7 대화 기록·되돌리기". canvas 줄 "(단계 4 … 초안)" → useFontDeps 포함·확정. (단계 5) 각주 한 줄: jobs `edit`·`attempts`, projects `history`·`edit`, core `history`·`edit_wire`·`apply_ops`·`diff`

## 8. 손대지 않아도 되는 것
- 백엔드 모듈 경계·D3 표·`jobs → settings(읽기)` 절·projects 화면 중개(jobs↔projects 0건)
- jobs 의 `ai::run::run` 주입 구조와 attempts·lifecycle 공용화 — 5.5 HTTP 가 그대로 올라탈 수 있다
- canvas 읽기 전용 계약(`data-el` 표식 1개만 더함)·화면 의존 방향·eslint 규칙
- ai 의 CLI 쪽 어댑터(claude·codex·agy)·exec·discover·keys 의 API 키 정책 — 5.5 에서도 cli 경로로 남는다
- projects/store.rs(5.5 무관)·generate_tests.rs·edit_tests.rs(더하지 않는 규칙이 있음)
- render 크레이트·fonts·presets·templates·assets(이번 단계 구조 변경 없음)
- `fontSource` 3벌 — 서로 로그 scope 만 다르다. 네 번째 사용처(F9 미리보기)가 생기면 그때 다시 본다

## 9. 대안 (점검 결론 전체)
- **안 A(권장) — 5.5 ADR + 안내 파일 + V-5·V-6 만**: 얻는 것은 5.5 첫 발주가 막히지 않고, 되돌리기 어려운 결정(V-3·V-4)이 구현 전에 정해진다는 점이다. 포기하는 것은 L-1~L-4 와 V-7 이 남는다는 점이다
- **안 B — A + V-7 + L-1·L-2**: 얻는 것은 제공자 칸 소유가 F2 쪽으로 정리되고 컴포넌트·함수 길이 위반이 0이 된다는 점이다. 포기하는 것은 발주 3~4건이다. L-1·L-2 는 5.5 와 무관한 파일이다
- **안 C — ADR 없이 5.5 구조안에서 한꺼번에**: 발주 수는 가장 적다. 하지만 V-3(저장 형식)이 구현 발주 안에서 암묵적으로 정해질 위험이 있다 → 비권장

## 10. 메인이 정할 것(권장 먼저)
1. **5.5 전 정리 범위**: (권장) 안 A / 안 B / 안 C
2. **settings.json `auth` 읽기**: (권장) 모르는 값은 그 id 만 기본값 + WARN(파일 유지) / 값 집합만 확정하고 엄격 유지 / 5.5 뒤로 미룸
3. **HTTP 자리**: (권장) ai 안(안 A, 하위 폴더 cli/api 는 5.5 구조안에서) / 새 형제 모듈 `api`
4. **OAuth 토큰 저장**: (권장) refresh 만 키링·access 는 메모리 / 묶음을 나눠 여러 항목에 저장 / 5.5 사전 실측으로 길이 확인 뒤 결정
5. **OpenRouter 무료 모델 목록**(spec F2 질문 후보): (권장) 고정 카탈로그(릴리스마다 갱신, 지금 `ModelChoice = &'static str` 규칙 유지) / 실행 중 목록 조회(자유 문자열이 요청 본문에 들어감)
6. **HTTP 실패 코드**(spec 질문 후보): (권장) E_NETWORK 신설(연결·DNS·TLS) + 429 → E_LIMIT·401/403 → E_KEY 재사용 / 모두 E_CLI 에 담기

## 11. 확인 못 한 것
- OAuth 토큰 실제 길이·Windows 자격 증명 저장 성공 여부 [모름 — 실측 안 함]
- `claude auth login`·`codex login` 이 TTY 없이 브라우저를 띄우는지 [모름]
- 읽지 않은 안내 파일: shell·presets(화면)·presets·fonts·templates·assets(백엔드)·render. 이번 단계에 변경이 적어 건너뜀 [추정]
- 함수·컴포넌트 길이는 근사 스크립트다(닫는 괄호 들여쓰기 기준). 화살표 함수는 덜 잡혔을 수 있다 [추정]
- Note 의 기존 항목은 providerError·fontSource·edit_tests 만 다시 확인했다
- `folder-check.py` 결과는 발주에 없어 쓰지 않았다. 변경 빈도는 `git log -n 400` 으로 대신했다
- 빌드·테스트는 실행하지 않았다(발주 지시)

## 12. 사용자 결정 (2026-12-10 사용자 확정)
- 5.5 전 정리 범위: 안 B — 5.5 ADR + 안내 파일 + V-5·V-6 + V-7(제공자·모델 고르기 부품을 features/settings 로) + L-1·L-2
- settings.json `auth` 읽기: 모르는 값은 그 제공자만 기본값(계정 로그인)으로 읽고 WARN, 나머지 설정·파일은 그대로
- HTTP 자리: 기존 ai 모듈 안(연결 방식별로 나눔, 하위 폴더 여부는 5.5 구조안)
- OAuth 토큰 저장: 갱신 토큰만 OS 키링, 접근 토큰은 메모리
- 질문 5(OpenRouter 목록)·6(HTTP 오류 코드)은 5.5 F2 재작성 때 묻는다
