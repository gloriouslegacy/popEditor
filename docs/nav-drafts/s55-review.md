# 단계 5.5 끝 구조 점검 (초안, architect 2026-12-15)

> 근거: docs/roadmap.md 5.5·5.5b·5.6 행 · docs/nav-drafts/s55-structure.md(발주 표 전체) · docs/structure.md · 모듈 안내 파일 12개(src-tauri·ai·ai/http·ai/auth·ai/usage·jobs·settings / features/settings·generate·editor·ipc·shell) · 코드(`wc -l`, 스크래치 스크립트로 인라인 테스트 앞 줄 수·한글 문자열 훑기, grep, 일부 Read) · `git log -n 150 --name-only`
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드는 고치지 않았다. 빌드·테스트는 돌리지 않았다(발주 지시).
> 우선순위: 높음 = 5.5b 첫 발주 전에 해야 비용이 가장 작음 · 중간 = 5.5b·5.6 안에서 비용이 생김 · 낮음 = 기록만

## 0. 결론
- **의존 방향 위반 0건** [실측]. ai → storage·tauri·settings 0건, settings → 다른 기능 모듈 0건, 화면 feature 간 내부 파일 import 0건, `@tauri-apps` 는 ipc 밖 0건.
- **가장 비싼 문제는 5.5b 다(S-3).** 백엔드가 오류 params 에 한국어 글자를 직접 넣는 곳이 있다. `short_name` 13곳, `status`, `field` 글자, 한국어 `example` 5개, `UNKNOWN_DETAIL` 2벌, 루프백 HTML [실측]. 영어 화면에서는 문장이 섞여 나온다. 고치는 방법은 둘이다. ① params 에 키를 싣고 화면이 문구로 바꾼다. ② Rust 가 언어 상태를 안다. ②는 ai·assets 가 settings 를 읽어야 해서 D3 위반이다. 그래서 **5.5b 명세 F 를 쓰기 전에 ①로 정해야 한다.**
- **옛 칸 두 벌이 아직 살아 있다(S-1).** `AiOverview.rows·badge·defaultProvider` 를 쓰는 운영 코드는 화면 `aiStore.setModel` 한 줄뿐이다 [실측]. 백엔드는 이 칸 때문에 `settings_get` 을 부를 때마다 옛 3행을 계산한다(`compute`·`Dot`·`ProviderRowDto`·`old_key`·`old_badge`). 그래서 5.5b·5.6 에서 AiOverview 칸을 하나 더할 때마다 rows·conns 두 길과 고정값 두 벌(`makeOverview`·`withConns`)을 함께 고쳐야 한다. 또 ai 의 `allow(dead_code)` 5개는 조건이 이미 낡았다. 이것들이 지금 죽은 코드를 clippy 에서 가리고 있다.
- **F12 미완 1건(S-2)**: CLI 로그인 실패 카드 문구 `로그인하지 못했습니다`(명세 F12 272줄)가 아직 없다. 넣을 자리인 `settings/login_session.rs` 가 347/350줄이라, 파일을 먼저 나눠야 한다.
- 5.5b 를 시작하기 전에 할 일: S-1(옛 칸 제거, 발주 3건), S-2(나누기 → 카드 키, 2건), S-3(결정 1개). 나머지(S-4~S-7)는 5.5b·5.6 발주와 함께 하면 된다.

## 1. 줄 수 (점검 항목 1) [실측 `wc -l` + 스크래치 스크립트, 인라인 테스트 앞 줄/전체]
| 파일 | 줄 | 상한 | 다음에 건드릴 일 | 우선순위 |
|---|---|---|---|---|
| src-tauri/src/ai/http/client.rs | 348 | 350 | HTTP 시간 제한·재시도 규칙 변경 때만 [추정 — 5.5b·5.6 계획 없음]. 안내 파일에 "늘리려면 먼저 나눔"이 이미 있다 | 낮음 |
| src-tauri/src/settings/login_session.rs | 347 | 350 | **S-2 카드 키**(+3줄 안팎) → 넘침 | **높음**(S-2) |
| src-tauri/src/ai/run.rs | 347 | 350 | HTTP 강도 전송(안내 파일 "임시: 강도 미전송")이 `RunInput` 을 건드릴 수 있음 [추정] | 중간 — 그 발주가 먼저 Cause 변환(L150~)을 `run_error.rs` 로 뺌 |
| src-tauri/src/assets/clipboard.rs | 345 | 350 | 5.5b `PASTED_NAME "붙여넣은 이미지"`(L24, S-3) | 낮음 — 상수 한 줄 교체라 줄 수는 늘지 않게 |
| crates/render/src/layout.rs | 343 | 350 | 단계 6 출력 [추정] | 낮음 |
| src-tauri/src/projects/store.rs | 340 | 350 | 5.5b `DEFAULT_NAME`(create.rs, store 아님) | 낮음(s5 L-3 그대로) |
| src-tauri/src/ai/auth/cli_login.rs | 338 | 350 | 계획 없음 | 낮음 |
| src-tauri/src/assets/mod.rs | 332 | 350 | 계획 없음 | 낮음 |
| src-tauri/src/lib.rs | 288 (`setup` 57줄 > 함수 50) | 350 | 5.6 `SkillStore` manage 가 setup 을 늘림 [추정] | 낮음 — 5.6 첫 발주에서 상태 등록을 `fn manage_states` 로 |
| 테스트 projects/edit_tests.rs · ai/http/image_tests.rs · ai/auth/cli_login_tests.rs | 494 · 494 · 487 | 500 | jobs 안내 파일처럼 "더하지 않음"을 적어 둘 것. ai/http·ai/auth 안내 파일에는 이 두 파일 줄이 없다 | 낮음(안내 파일) |
| 테스트 conn_e2e 469 · usage/codex_tests 469 · generate_tests 468 · commands_tests 465 · settings/store_tests 463 | | 500 | 새 테스트는 새 파일로(규칙 있음) | 낮음 |
| 화면 TS/TSX | 최대 Attachments 305 · SubCard 304 / 테스트 최대 AppFrame.test 417 | 350·500 | 330 넘는 운영 파일 0개 | — |

- 인라인 테스트 때문에 전체 줄 수만 큰 파일: fonts/store.rs 297/492 · presets/store.rs 240/488 · smoke.rs 296/471 · core/validate_design.rs 170/393 [실측]. 코드 줄은 여유가 있어 지적하지 않는다.
- 최근 150커밋 변경 빈도 상위 ∩ 크기 상위 [실측]: settings/commands.rs(13회, 294) · lib.rs(13회, 288) · ipc/settings.ts(12회, 188) · ai/http/run.rs(10회) · ai/run.rs(8회, 347). 5.5b 가 다시 건드릴 것은 ipc/settings.ts·settings/commands.rs 다(S-1·S-3).

## 2. 호출 경로 확인 [실측 부분 — 해당 함수 Read]
- `settings_get` → `commands::build` → ① `conn_commands::board_dto` → `ai::board(&Inputs)` (새 길) ② `ai::overview(rows, order)`·`ai::usable`·`old_key`·`ProviderRowDto` (옛 길, S-1). 화면은 ①만 표시한다.
- `jobs_generate` → `commands::accept` → `lifecycle::providers`(`ai::board`, `non_sub: &[]`) → `select::resolve` → `generate` → `ai::run::run` → 전송 Http 면 `http::run`, Cli 면 exec. 저장소(settings)는 `SettingsStore::get()` 읽기만 한다. 경계 위반은 없다.

## 3. 지적 표 (최대 7)
| # | 무엇 · 위치 | 크기 | 비싸지는 변경(시나리오) | 제안 | 우선순위 |
|---|---|---|---|---|---|
| S-1 | **옛 칸 두 벌** (점검 항목 2). 백엔드: settings/dto.rs `AiOverview.rows·badge·default_provider`·`ProviderRowDto`·`old_badge`·`dot_str`·`login_str`·`plan_str` · commands.rs:227-269 `old_key`·rows_dto · ai/overview.rs:9-95 `Dot`·`Overview`·`compute`·`dot` · ai/mod.rs:27 재수출 · `ProviderSpec.display_name·image_input·key_env`(mod.rs:32-56, 마지막 쓰임이 rows_dto·cleared_envs — key_env 둘은 `KNOWN_KEY_ENVS` 에 이미 있음) · `StatusRow.image_input`(status.rs:35) · 낡은 `allow(dead_code)` 5개(ai/mod.rs:9·20, provider.rs:10·63·78·82 — "F6 jobs 에서 사용" 등). 화면: ipc/settings.ts:14 `ProviderRowDto`·:86-91 · ipc/index.ts:10 · aiStore.ts:102 · overview.testkit.ts `withConns`·rows 고정값 · 테스트 6개(chip·chat·undo·model·provider·settings.logic) | 백엔드 약 150줄 + 테스트(commands_tests 7곳, overview_tests 약 70줄) [실측·추정]. 화면 운영 1줄 + 테스트 6파일 | ① S-4 의 모델 짧은 이름표 칸을 `ChoiceDto` 에 더하면 rows·conns 두 길에 다 실리고, 고정값 두 벌을 모두 고쳐야 한다. ② 5.5b 에서 `display_name "ChatGPT/Codex"`(이미 없어진 연결 이름)가 Rust 한국어 밖 글자로 남아 문구 원천 규칙을 깬다. ③ `allow(dead_code)` 가 죽은 칸을 clippy 에서 가린다(사용자 규칙 "안 쓰는 코드 금지") | 화면 → 백엔드 순서로 지운다. 같은 릴리스 안 IPC 라 호환 기간이 필요 없다. `usable` 은 `sub_state` 가 쓰므로 private 로 남긴다. `Unusable::code` 는 rows_dto 만 쓰면 함께 지운다. `Badge` 는 board·jobs select 가 쓰므로 유지한다. `cleared_envs` 는 `KNOWN_KEY_ENVS` 만 쓰게 한다(S-6 과 이어짐) | **높음** |
| S-2 | settings/login_session.rs 347 — `Logins`·`Inner`·`Turn`·`Held`·`close`(L26·L62-166, 약 110줄)와 명령·`relay`·`forward`·`last_event`(L168-347)가 한 파일에 있다 + **CLI 로그인 실패 카드 키 없음**(`last_event` L331-336 이 `E_LOGIN{provider}` 만 보냄, messages 에 `로그인하지 못했습니다` 키 없음 [실측]) | 347/350 | 명세 F12 272줄 "로그인 명령이 실패하면 카드에 `로그인하지 못했습니다` + `다시 시도`"를 지키려면 card param 한 줄과 테스트 단언이 들어간다. 지금 넣으면 350줄을 넘어 `분할 필요` 로 돌아온다 | ① 순수 이동: `Logins`·`Held`·`Turn`(앱 전체 로그인 자리 규칙)을 `settings/login_slot.rs` 로 옮긴다. `#[path]` 한 줄을 추가하고 공개 진입점은 그대로 둔다. "로그인 하나 규칙이 바뀔 때"와 "명령·이벤트 전달이 바뀔 때"로 경계를 긋는다. ② `last_event` 의 CLI 실패에 `card: L_AI_LOGIN_FAILED` 를 싣는다(`cli_logout` 의 `L_AI_LOGOUT_FAILED` 와 같은 꼴). 화면 `cardText` 가 이미 `params.card` 를 쓴다 [실측 SubCard.tsx:31]. 그래서 화면 코드는 바뀌지 않는다 [추정] | **높음** |
| S-3 | **백엔드가 글자를 렌더해 params 에 넣음** (점검 항목 5). `short_name()`(=`error::text(label_key)`) 운영 13곳(run.rs:202 RunError·select.rs:30·cli_plan·cli_logout·openrouter·login_*) · select.rs:30 `status: text(status)` · keys.rs:93 · clipboard.rs:334 `field: text("L_FIELD_ATTACH")` · 한국어 `example`: KEY_EXAMPLE 3벌(ai/keys.rs:14·settings/commands.rs:23·화면 keyInput.ts:17) + cli_plan.rs:114 + model.rs:101 `"CLI 기본값"` + presets `"봄세일"` · `UNKNOWN_DETAIL "알 수 없는 오류"` 2벌(run.rs:22·http/classify.rs:8) · loopback.rs:20 HTML 본문 · clipboard `PASTED_NAME` · projects/create.rs `DEFAULT_NAME "새 프로젝트"` · prompt.rs:33·edit_prompt.rs:30 "문구는 한국어로" | Rust 약 25곳 [실측 grep·스크립트] | 5.5b 에서 English 를 고르면 `E_PROVIDER_UNUSABLE: … (로그인 필요)`·`E_FORMAT … 1~512자, 공백 없이` 처럼 문장이 섞인다. 그런데 Rust 가 언어를 알게 하면 ai·assets·jobs 가 settings(언어 칸)를 읽어야 한다. ai→settings 는 D3 역방향이고, assets→settings 는 새 가로 의존이다 | **params 는 키·id 만 싣고 화면이 문구로 바꾼다** [제안]. `provider` 는 연결 id 를 싣고 화면이 `L_CONN_<ID>` 로 바꾼다. `status`·`field`·`example`·`card`·`detail` 은 키 또는 언어 중립 값을 싣는다. `formatError` 는 정해 둔 param 이름 목록만 한 단계 키 해석을 한다(사용자 원문 detail 은 해석하지 않음). `UNKNOWN_DETAIL` 은 키 `L_AI_UNKNOWN_DETAIL` 하나로 합친다. 저장 데이터(DEFAULT_NAME)·첨부 이름·루프백 페이지·AI 지시문 언어는 5.5b 명세 F 질문으로 넘긴다. 되돌리기는 쉽다(앱 안 IPC) | **높음**(결정) — 구현은 5.5b 첫 발주 |
| S-4 | **모델 고르기 세 벌 + 연결 글자 도우미 흩어짐** (점검 항목 3). KeyCard.tsx:166 `ModelPick`(null → `models[0]`) · SubCard.tsx:158 `CliPick`(null → `CLI 기본값`, 나머지 약 45줄 동일) · ConnPopover.tsx:20 표시 함수(같은 null 규칙을 세 번째로, 이름 `setModel` 이 aiStore.setModel 과 겹침). `statusKey`(ConnBadge.tsx:12)와 `stateKey`(SubCard.tsx:29)의 정규식이 같다. 연결 이름 함수가 `connName`(KeyCard)·`shortName`(ConnPopover)·SubCard:61 직접 조립으로 셋이다. KeyCard.tsx 를 6파일이 import 한다(connName·actName·takeError·ModelPick·CardProps — ConnBadge·providerError·ConnPopover·FreeCard·SubCard·AiSection) | 화면 약 60줄 중복 [실측] | ① 남은 일 "모델 짧은 이름표를 choice 에" 하나에 ModelPick·CliPick·ConnPopover·ConnChip 네 곳을 고쳐야 한다. ② 5.5b 키 검사 때 동적 키 조립 16곳(SubCard 6·KeyCard 2·ConnPopover 3·ConnBadge 1·UsageSettings 1·summary 3 [실측])을 여러 파일에서 찾아야 한다. ③ 카드 화면만 고쳐도 배지·칩 테스트가 KeyCard import 로 함께 흔들린다 | `features/settings/connText.ts`(순수: connName·shortName·subStateKey·statusKey·effortKey·modelLabel — "연결·상태 글자 키 규칙이 바뀔 때")를 만들고, `ModelPick.tsx` 하나(전송 cli 면 `CLI 기본값` 줄, http 면 첫 모델)로 합친다. 그 뒤 짧은 이름표는 `ChoiceDto` 에 **덧붙이는 칸** `shorts: {모델 id: 짧은 이름}`(카탈로그 모델만)으로 넣는다. `models: string[]` 소비처를 그대로 두는 가장 단순한 안이다. 대안은 `models: [{id, short}]` 로 바꾸는 것인데, 소비처·테스트가 모두 바뀐다 | 중간 |
| S-5 | **`Inputs.non_sub` 를 호출자가 넘김** + 계정 종류 칸 없음(점검 항목 4). `non_sub: &[]` 운영 3곳(conn_commands.rs:95·jobs/lifecycle.rs:115·usage_commands.rs:123) + 벤치 2곳 [실측]. `StatusRow` 에는 plan(Free/Paid/Unknown)만 있다 | — | 명세 F12 238줄 `연결됨 · <종류>`·`구독이 아닌 방식으로 로그인됨` 을 구현하면 판별 값이 CLI 상태 출력에서 나온다. 지금 모양이면 settings·jobs 두 모듈 3곳이 각자 그 값을 만들어 넘겨야 한다(새 종류 1개 → 2모듈) | 판별을 `parse_status`(claude.rs·codex.rs, 순수)로 옮긴다. `StatusRow.account: Account{Unknown, NotSub, Kind(고정 키)}` 로 두고 overview 가 `NotSubscription` 을 정한다. `Inputs.non_sub` 는 지운다. 화면 칸 `ConnRow.account` 는 **문구 키**만 싣는다(S-3 규칙, CLI 원문 금지). 착수 전에 claude·codex 상태 출력 실측이 필요하다 [모름 — codex 미설치] | 중간 |
| S-6 | **비밀 env 목록 두 벌**. assets/pdf.rs:22 `AI_KEY_ENVS` 4개 ↔ ai/exec.rs:21 `KNOWN_KEY_ENVS` 17개 + PROVIDERS key_env [실측]. 주석에 "바뀌면 함께"라고 적혀 있는데 이미 13개가 어긋났다 | 2곳 | 새 키·엔드포인트 env 를 ai 목록에 더해도 PDF 자식 프로세스에는 그대로 상속된다. 테스트(pdf_tests)는 4개만 본다. 실제 피해는 작다(PDF 자식은 네트워크·AI 를 쓰지 않음 [추정]). 다만 "단일 원천"이라고 적힌 안내 파일이 거짓이 된다 | `redact::SECRET_ENVS`(17개)를 단일 원천으로 둔다. ai `cleared_envs` 와 assets pdf 가 함께 쓴다. D3 에는 `assets → redact` 간선 한 줄을 더한다(redact 는 바깥을 모르는 잎 모듈이라 순환이 없다). 대안 B: `platform::prepare_child` 에 목록을 넣는다 — OS 차이 모듈의 역할이 아니다. 대안 C: assets → ai — 새 가로 의존이다(기각) | 중간 |
| S-7 | **features/settings 파일 34개**(+ usage/ 하위 폴더) [실측 `ls`]. s55-structure §2-2 의 도입 조건 "30개를 넘으면 `cards/`·`chip/` 하위 폴더"를 이미 넘었다 | 34 | 5.5b 가 일반 절에 언어 선택을 더하고, 5.6 이 스킬 절(목록·추가·켜기·검색)을 더하면 40개를 넘는다 [추정]. generate·editor 가 쓰는 칩 부품과 설정 카드가 한 폴더·한 안내 파일(30줄)에 섞여 파일 표가 들어가지 않는다 | `features/settings/chip/`(ConnChip·ConnPopover·Chip.module.css·connChoice·providerError + 테스트 — "생성·편집기 연결 고르기 규칙이 바뀔 때")로 나누고 안내 파일을 하나 더 둔다. index.ts 공개 이름은 그대로라 generate·editor 는 바뀌지 않는다. 대안: 5.6 스킬 절을 `skills/` 하위 폴더로만 만들고 칩은 그대로 둔다 — 발주는 1건 줄지만 안내 파일 30줄 문제는 남는다 | 중간 — 5.6 첫 발주 전 |

## 4. 기록만 (지적 아님, 시나리오 약함)
| 무엇 | 위치 | 크기 | 제안 | 우선순위 |
|---|---|---|---|---|
| `Switch` 두 벌 + `Choice` 두 벌, **접근성 역할이 다름**(일반 절 `radiogroup`·radio / 사용량 `group`·`aria-pressed`) [실측] | GeneralSection.tsx:35·UsageSettings.tsx:15 · CSS `.sw`·`.seg` 두 벌(Sections.module.css:41-140·UsageSettings.module.css:42-110) | 약 20줄 + CSS 약 70줄 | 같은 일을 하는 컨트롤이 화면마다 다르게 읽힌다. `Switch` 는 `ui/` 로 옮긴다(동일 코드). `Choice` 는 radiogroup 하나로 맞추는데, 사용량 테스트의 `aria-pressed` 질의가 바뀐다 | 낮음 |
| 사용량 연결 목록 두 벌 `["claude","codex","agy","openrouter"]` | usage/view.ts:10 · UsageSettings.tsx:12 | 2줄 | view.ts 를 export 해서 한 곳으로 | 낮음 |
| FreeCard 가 상태 키·점 색을 화면에서 계산(SubCard 는 백엔드 lamp) | FreeCard.tsx:22-28 | 7줄 | 규칙 "백엔드 응답을 표시만"과 어긋난다. OpenRouter 상태가 늘어나면 board 의 무료 행 state 로 옮긴다(도입 조건: 상태 4개 이상) | 낮음 |
| 가짜 CLI 폴더: 예측 가능한 이름 `temp_dir()/popeditor-{run,login}-<pid>-<tag>` + `create_dir_all`(이미 있는 폴더·링크를 그대로 씀). 실행 파일 0755 [실측 fake_cli.rs:41·cli_login_tests.rs:28·platform/other.rs:190]. 같은 패턴인 테스트 파일 13개 | ai·settings·jobs 테스트 | — | 운영 `workdir` 는 이미 난수 + `create_dir` 다. 테스트 도우미 `fake_cli::dir(tag)`(난수·`create_dir`·0700·Drop 삭제)를 하나 만들어 13곳이 쓰게 한다. 공용 기계·CI 에서 다른 사용자가 미리 폴더를 만들어 두면 대신 실행되는 경로를 막는다 | 낮음(테스트 한정) |
| `#[cfg_attr(not(test), allow(dead_code))] // F6 jobs 에서 사용` 등 5개 | ai/mod.rs·provider.rs | 5줄 | S-1 발주에 포함 | (S-1) |
| `ConnPopover` 의 표시 함수 이름이 `setModel` | ConnPopover.tsx:20 | 1줄 | S-4 에서 `modelLabel` 로 | (S-4) |
| `useAutosave` 시각 `hhmm` 직접 조립 · 사용량 `spanText` | editor/useAutosave.ts:39 · usage/view.ts:138 | — | 5.5b 명세 "날짜/숫자 표기" 결정 뒤 정리한다. 지금은 24시간 HH:MM 이라 영어에서도 읽힌다 [추정] | 낮음 |

## 5. 5.5b(한국어·English, C15) 전에 문구 구조에서 정할 것 [실측 + 제안]
- 지금 구조 [실측]: `shared/messages.ko.json` 평평한 키 457줄(L_ 356·I_ 63·E_ 34). TS 는 `ui/messages.ts` 가 모듈 상수로 정적 import 하고, Rust 는 `error.rs` 가 `include_str!` 한 뒤 `text()`·`message()` 로 쓴다. 표·등록표는 키만 담는다(ORIENT_KEY·CHECK_TEXT·screens `label` getter). import 할 때 렌더하는 문구는 0개다. `React.memo` 사용도 0개다.
- 제안 순서:
  1. **S-3 규칙을 명세 F 로 확정** — params 는 키·id 만, 사람 글자 렌더는 화면 한 곳. 그러면 Rust `error::text` 는 진단용 `message()` 와 치명 대화상자에만 남는다.
  2. 파일: `messages.en.json`(같은 키)을 추가한다. Rust 는 두 파일을 다 include 한다(치명 대화상자는 OS 언어). 검사 테스트 하나(키 집합 같음·자리표시 `{name}` 집합 같음)를 Rust error_tests 또는 TS messages.test 에 둔다. 동적 키 16곳은 키 집합 비교로 함께 잡힌다. 단 그 동적 키가 ko 에 있다는 기존 검사가 있는지는 [모름].
  3. 화면 전환: `format()` 이 모듈 상수를 읽는 구조다. 그래서 언어 store(useSyncExternalStore)를 AppFrame 에서 구독하고, 트리를 리마운트하지 않고 다시 그린다 [추정 — memo 0개라 가능]. `key={lang}` 리마운트는 생성 폼·대화 입력을 잃으므로 비권장. `<html lang>` 은 `useGeneralAttrs` 에서 단다(index.html 고정값 [실측 lang= 1곳]).
  4. 명세 질문 후보: 저장 데이터 기본값(`새 프로젝트`)을 만든 때 언어로 둘지 / 붙여넣은 첨부 이름 / 루프백 완료 페이지 언어 / AI 지시문 "문구는 한국어로" → "입력 언어로" (C15 시안 문구 = 입력 언어) / 날짜·숫자 표기.
  5. 테스트: 화면 테스트 대부분이 한국어 글자로 찾는다 [추정]. 테스트 기본 언어를 ko 로 고정한다(test/setup.ts). 영어 테스트는 전환 전용 몇 개만 둔다.

## 6. 변경 축별 "새 종류 하나 추가 시 수정 파일 수" (5.5 뒤) [실측 grep]
- V3 새 HTTP 키 연결: ai/conn.rs · catalog.json · http/<방언>.rs + run.rs 방언 표 · links.rs(설치·사용량 주소면) · messages(`L_CONN_<ID>`·`_FULL`·`_SHORT`) + **화면 ipc/settings.ts `ConnId` 유니언**(손으로 옮긴 DTO, 규칙상 피할 수 없음). 사용량을 보이면 `UsageProvider`·view.ts·UsageSettings.tsx 두 목록까지 늘어난다 → 기록만(§4)
- V3 새 CLI 구독: + `SubId` 유니언·`LoginConn` 유니언·cli_plan 표 — 화면 유니언 3개. 5.5 구조안 §2-3 의 "화면 0" 과 다르다. 유니언은 타입 안전을 위해 둔 것이라 지적하지 않는다
- 연결 상태 판별 1종(구독이 아닌 방식·계정 종류): 지금 settings·jobs 2모듈 3곳 → S-5 뒤 ai 1모듈
- 화면 언어 1종(5.5b 이후 세 번째 언어): messages.<lang>.json + 언어 목록 1곳 [제안 — S-3 을 하면]. 안 하면 Rust 에도 언어 분기가 생긴다

## 7. 발주 묶음 제안 (발주 1건 = 완료 기준 1개 · 파일 ≤5)
1. **S-2a** 순수 이동(effort medium): settings/login_session.rs · 새 settings/login_slot.rs · settings/commands.rs(`#[path]`) [· login_session_tests.rs use 경로] — 완료: 공개 진입점 불변·두 파일 ≤300·`cargo test settings::` 통과 → **S-2b** 카드 키: login_session.rs · shared/messages.ko.json · login_session_tests.rs · features/settings/SubCard.test.tsx — 완료: F12 272줄 문구·`다시 시도`
2. **S-1** 3건 직렬: (a) 화면 테스트 고정값 옮기기 — overview.testkit.ts(`withConns` 삭제) · editor/chip·chat·undo.test.tsx (b) generate/model·provider.test.tsx · settings/settings.logic.test.ts · aiStore.ts(rows 낙관 삭제) (c) 백엔드+ipc — settings/dto.rs · settings/commands.rs · ai/overview.rs(+ overview_tests) · ai/mod.rs(재수출·ProviderSpec 칸·allow 5개) · ipc/settings.ts·index.ts. (c)는 파일이 6~7개라 백엔드·ipc 둘로 나눈다. 완료: 각 단계 테스트 통과, 마지막에 `rows`·`defaultProvider` grep 0
3. **S-4** 2건 + 이름표 1건: (a) connText.ts 새 · ConnBadge · ConnPopover · providerError · SubCard(stateKey 삭제) (b) ModelPick.tsx 새 · KeyCard · SubCard(CliPick 삭제) · FreeCard · KeyCard.test (c) 이름표 — settings/dto.rs `shorts` · ipc/settings.ts · overview.testkit.ts · connText.ts · ConnPopover.test.tsx
4. **S-6**: redact.rs · ai/exec.rs · assets/pdf.rs · assets/pdf_tests.rs (+ 메인이 baseline D3 한 줄) — 완료: 두 곳이 같은 목록·pdf 테스트가 17개 확인
5. **S-3** 은 결정 → 5.5b 명세 F → 첫 발주 "params 키화"(ai/run.rs 는 347줄이라 그 발주가 먼저 나눔). **S-5·S-7** 은 각각 5.5 실측 뒤·5.6 첫 발주 전에 한다

## 8. 손대지 않아도 되는 것
- 백엔드 모듈 경계·D3 표(S-6 간선 한 줄 외)·ai 하위 폴더 3개(http·auth·usage) 배치 — 위반 0, 안내 파일과 일치 [실측 파일 표 대조는 ai·http·auth·settings·jobs 만]
- jobs 의 `ai::run::run` 주입·attempts·select 구조, conn_e2e 종단 시험 — 연결 7종이 이 위에 그대로 올라가 있다
- `ai/http/client.rs` 348 — 5.5b·5.6 에 건드릴 계획이 없다. 건드릴 때 나눈다(안내 파일 규칙 있음)
- `Badge` enum(board·jobs select 가 씀), `usable`(sub_state 가 씀) — S-1 에서도 남긴다
- 화면 의존 방향·eslint 규칙·ipc 손 DTO 방식(tauri-specta 도입 조건은 s55 §3 그대로)
- 인라인 테스트로 큰 fonts/presets store·smoke·core validate 계열 — 코드 줄에 여유가 있다
- 문구 표(ORIENT_KEY 등)가 키를 담는 방식 — 5.5b 에 그대로 맞는다

## 9. 메인·사용자가 정할 것 (권장 먼저)
**결정(2026-12-15 사용자 확정)**: 1 → params 는 키·id 만, 화면이 문구로 바꿈 · 2 → 지금(5.5b 전) 옛 칸 제거 · 4 → 한 목록으로 합침(`redact::SECRET_ENVS`) · 5 → 5.6 전 `chip/` 분리 · 3(계정 종류)은 CLI 상태 출력 실측 뒤 다시 묻는다

1. **5.5b 백엔드 오류 문구**(S-3): (권장) params 는 키·id 만 싣고 화면이 문구로 바꿈 / Rust 가 언어 칸을 읽어 직접 렌더(D3 역방향 생김) / 백엔드 오류 params 만 한국어로 남김
2. **옛 칸(S-1) 제거 시점**: (권장) 5.5b 전 지금 / 5.5b 첫 발주와 함께 / v0.1.0 뒤
3. **계정 종류·구독 아님 판별(S-5)**: (권장) CLI 상태 출력 실측 뒤 고정 키 enum 으로 StatusRow 에 / CLI 원문 문자열을 표시 / v0.1.0 범위에서 뺌(`연결됨` 만)
4. **비밀 env 단일 원천(S-6)**: (권장) `redact::SECRET_ENVS` / 복제 유지 + 같은지 비교하는 테스트 / platform 으로
5. **features/settings 하위 폴더(S-7)**: (권장) 5.6 전 `chip/` 분리 / 5.6 스킬 절만 `skills/` 로 / 나누지 않음

## 10. 확인 못 한 것
- 빌드·테스트·clippy 를 돌리지 않았다. S-1 의 "지우면 죽는 칸"은 grep 기준이다. clippy 가 더 찾을 수 있다 [추정]
- claude·codex CLI 상태 출력에 계정 종류·인증 방식이 실리는지 [모름 — 실측 안 함, codex 미설치]
- `Logins` 를 옮길 때 login_session_tests 의 private 접근 여부 [모름 — 테스트 파일 미열람]
- 읽지 않은 안내 파일: ui·canvas·domain·projects·presets·home(화면), platform·assets·projects·fonts·presets·templates·core·render(백엔드). assets 는 pdf.rs·clipboard.rs 만 직접 봤다
- TS 메시지 키 사용처 검사 테스트(ui/messages.test.ts)의 범위, 동적 키 포함 여부 [모름]
- `folder-check.py` 결과는 발주에 없어 쓰지 않았다
