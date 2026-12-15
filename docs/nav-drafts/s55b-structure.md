# 단계 5.5b 분할안 — 화면 언어 한국어·English (F14) (초안, architect 2026-12-15)

> 근거: docs/spec/popeditor.md F14(원천) · docs/nav-drafts/s55-review.md S-3·§5 · docs/design/ui.md `## 문구` · docs/design/baseline.md D3 · 안내 파일(app·src-tauri·ui·ipc·shell·features/settings·projects·assets·presets·templates·core·jobs·settings(Rust)) · 코드 실측(스크래치 스크립트로 문자열 리터럴 훑기, grep, 일부 Read)
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드는 고치지 않았다. 빌드·테스트는 돌리지 않았다.
> 모든 구현 발주 Note 고정 두 줄: "주석 처리한 코드·안 쓰는 코드·불필요한 주석을 남기지 않는다" · "참고한 외부 앱 이름·출처를 코드·주석·커밋에 쓰지 않는다". `npm run tauri dev` 프로세스를 죽이지 않는다.

## 0. 결론
- 발주 **36건**(문서 1 + 구현 35, 그중 1건은 질문 Q4 답에 달림). 순서: 문서(용어표) → 새 ko 키 등록 → 화면 키 해석 → params 키화(모듈별 8건) → en 번역 5건(마지막에 T14.1) → 언어 상태·설정 칸·html lang → 날짜·숫자 → 지시문 → Rust 두 언어 → 저장 기본 글 8건 → 치명 대화상자·완료 페이지 → T14.9.
- **D3 경계는 바뀌지 않는다** [실측+추정]. 새 모듈 간선이 없다. 언어 고르기는 `error`(바깥을 모름)에 `Lang` 를 두고 각 명령이 인자로 받는다. 화면 쪽 `ipc` 는 `ui` 를 못 읽으므로(ipc 안내 파일 금지 목록) 언어 값은 **부르는 feature 가 인자로** 넘긴다.
- 가장 비싼 문제: **화면 상태에 이미 만든 글을 넣어 둔 곳 23곳(15파일)** [실측 grep]. 이런 곳은 언어를 바꿔도 즉시 바뀌지 않는다. F14 의 "모든 화면 글 즉시"를 글자 그대로 지키면 발주가 3~4건 늘어난다 → 질문 Q4(사용자).
- 두 번째로 비싼 것: `provider` param 을 상표 이름(`Claude`)에서 키로 바꾸는 일. 영향이 ai·settings·jobs 3모듈 10곳과 그 시험까지 간다. 그런데 한국어 글자는 원래 없다(L_CONN_<ID> 값이 모두 영문 [실측]) → 질문 Q1.

## 1. 사전 실측 [실측]
### 1-1. Rust 운영 코드의 한글 문자열 리터럴
기준: `src-tauri/src`·`crates/*/src`. 주석, `#[cfg(test)]` 블록, `_tests.rs`·`#[cfg(test)] mod` 로 붙는 파일(fake_cli·real_cli_*bench·fake_server·cache_fakes 포함), `crates/*/tests/`, `log::*!`·`with_cause` 인자는 뺐다(스크래치 렉서). 로그 매크로 안의 한글은 0개였다(grep 교차 확인).
- 합계 43 = 허용 목록(AI 지시문) 20 + **정리 대상 23**

| 모듈 | 파일:줄 | 개수 | 내용 | 처리 발주 |
|---|---|---|---|---|
| jobs(허용) | jobs/prompt.rs 16·33·94~180 | 16 | 생성 지시문 | #23(문장 1개만 바꿈) |
| jobs(허용) | jobs/edit_prompt.rs 12·30·65·69·72 | 4 | 수정 지시문 | #23 |
| core | crates/core/src/template.rs:65-70 | 6 | 자리표시 `제목`·`부제목`·`본문`·`가격`·`필수 문구`·`텍스트` | #29 |
| core | crates/core/src/preset.rs:122·124 | 2 | ` 복사본`·` 복사본 {i}` | #28 |
| error | error.rs:231-233 | 3 | `pixels_text` 의 `천`·`백`·`만` | #9(삭제) |
| ai | ai/run_error.rs:6 · ai/http/classify.rs:8 | 2 | `UNKNOWN_DETAIL "알 수 없는 오류"` 두 벌 | #3 |
| ai | ai/keys.rs:14 | 1 | `KEY_EXAMPLE "1~512자, 공백 없이"` | #5 |
| ai | ai/model.rs:101 | 1 | example `"CLI 기본값"` | #5 |
| ai | ai/auth/cli_plan.rs:114 | 1 | `1~{max}자, 공백 없이` | #6 |
| ai | ai/auth/loopback.rs:19 | 1 | 완료 페이지 HTML(`lang="ko"`) | #34 |
| ai | ai/http/mod.rs:17 | 1 | `cfg_attr(expect = "…")` 사유 글(속성, 화면 아님) | #35(속성 제외 또는 영문화) |
| settings | settings/commands.rs:20 | 1 | `KEY_EXAMPLE` 세 번째 벌 | #7 |
| assets | assets/clipboard.rs:24 | 1 | `PASTED_NAME "붙여넣은 이미지"` | #31 |
| presets | presets/mod.rs:29 | 1 | `EXAMPLE_PROJECT "봄세일"`(presets_validate 파일명 예시) | #10 |
| projects | projects/create.rs:16 | 1 | `DEFAULT_NAME "새 프로젝트"` | #30 |
| projects | projects/store_fs.rs:152 | 1 | `외 {}개` — `summarize` 결과가 `log::warn!` 에만 감(로그 글, 위치상 매크로 밖) | #35(영문화) |

### 1-2. TS 운영 코드의 한글 리터럴 (`src/`, 시험·testkit·`test/`·`gen/` 제외)
- 2개뿐: `features/settings/keyInput.ts:17` example `1~512자, 공백 없이`(#5) · `ui/messages.ts:16` DEV 콘솔 경고 템플릿(#16 에서 영문으로)
- 화면 글은 이미 모두 카탈로그 키다. JSX 안 한글은 모두 `{/* */}` 주석이다(grep 교차).
- 동적 키 조립은 12곳으로 줄었다(s55-review 의 16곳에서 connText 로 모임): editor/summary.ts 3 · usage/UsageSettings.tsx:96 · settings/connText.ts 4 · SubCard.tsx 3 · chip/ConnPopover.tsx:32. T14.1 의 키 집합 비교로 함께 잡힌다.

### 1-3. 백엔드가 params 에 사람 글자를 싣는 곳
| 칸 | 위치 | 지금 값 | 처리 |
|---|---|---|---|
| provider | ai/run.rs:105 · ai/keys.rs:93(`error::text(c.label_key)`) · ai/auth/openrouter.rs:108·129 · ai/auth/cli_plan.rs:118 · ai/auth/cli_logout.rs:58·65 · settings/login_commands.rs:107 · settings/login_session.rs:229 · jobs/select.rs:30 | `short_name` = `L_CONN_<ID>` 값(모두 영문 상표 이름 — 한글 0) | Q1 → #3·#5·#6·#7·#8 |
| status | jobs/select.rs:30 `text(status)` | 카드 상태 글(`로그인 필요` 등 한국어) | #8 — 키 그대로 실음 |
| field | assets/clipboard.rs:334 `error::text("L_FIELD_ATTACH")` | `첨부 파일` | #9 — 키 그대로 실음 |
| example | 1-1 의 KEY_EXAMPLE×3·cli_plan·model | 한국어 | #5·#6·#7 |
| detail | UNKNOWN_DETAIL×2(http 방언 4파일이 classify 상수를 씀) | 한국어 | #3 — 상수 **값만** 키로(방언·http 시험은 상수를 비교하므로 안 바뀜) |
| limit | ai/run_error.rs:94 · assets/clipboard.rs:269 `pixels_text` | `4천만` | #4·#9 — 숫자만, 화면이 만 단위 |
| (이벤트) name | jobs/events.rs:25 · generate.rs:209 · edit.rs:128 `ProviderRef.name` | 상표 이름(한글 0). chat.json 에 그대로 저장됨 | **바꾸지 않음** [제안] — 저장 데이터 뜻이 바뀌지 않게 |
| (DTO) templateName·name | jobs/normalize.rs:28 · templates_list | 내장 템플릿 이름(builtin.json, 한국어) | #32(Q5) |
| (DTO) fileNameExample | presets/mod.rs:191 | `봄세일…` | #10(Q3) |
| (오류 직렬화) message | error.rs:176 `AppError` 직렬화의 `message` 칸 = ko 문구 | 화면 표시 0곳(ipc 안내 파일 "진단용") | Q6 |

### 1-4. 날짜·숫자 표기 함수
- `ui/format.ts:2 formatDateTime` (앞 16자 잘라 `YYYY-MM-DD HH:MM`, 시간대 변환 없음) ← projects/ProjectCard.tsx:35 · home/RecentProjects.tsx:102
- `editor/useAutosave.ts:39 hhmm` (저장 시각 HH:MM, 95·136줄)
- `generate/Attachments.tsx:21 sizeText` (KB 반올림·MB `toFixed(1)` — 천 단위 쉼표 없음)
- `settings/usage/view.ts:128 spanText`·`resetText`·`agoText` (상대 시간, 이미 키 `L_AI_USAGE_SPAN_*` — en 번역만)
- Rust `error.rs:222 pixels_text` (ko 만 단위, 호출 2곳) → 화면으로 옮김
- `Intl`·`toLocale*` 사용 0곳. 개수 표시(`{n}`)의 쉼표 적용 대상 전체 목록은 [모름] — N2 가 grep 으로 찾는다

### 1-5. 기본 글 만드는 곳
| 글 | 위치 | 명령 | 화면 호출처 |
|---|---|---|---|
| `새 프로젝트` | projects/create.rs:16·148 (프롬프트 앞 20자가 비면) | `projects_create` | generate/ResultGallery.tsx:49 → ipc/projects.ts:36 |
| `붙여넣은 이미지 <n>` | assets/clipboard.rs:24·266·297 | `assets_paste` | generate/Attachments.tsx:153 → ipc/assets.ts:34 |
| ` 복사본`·` 복사본 <n>` | core preset.rs `copy_name` ← presets/store.rs:226 | `presets_duplicate` | presets/PresetsScreen.tsx:50 → ipc/presets.ts:31 |
| 자리표시 6종 | core template.rs `placeholder` ← `from_design` ← templates/store.rs:158 | `templates_save` | editor/SaveTemplateDialog.tsx:51 → ipc/templates.ts:11 |
| 내장 템플릿 이름 10종 | resources/templates/builtin.json `name`(id `builtin-{sale,new,event,floor,brand}-{portrait,landscape}`) | templates_list · 생성 결과 `templateName` | generate/TemplateGallery.tsx · VariantCard.tsx:48 |

### 1-6. 문구 원천 읽는 구조
- 화면: `ui/messages.ts`(27줄)가 `messages.ko.json` 을 모듈 상수로 정적 import 한다 → `format(code, params)`·`formatError`. 언어 상태는 없다. ui 허용 의존은 `react`·`messages.ko.json` 뿐이다. ipc 는 ui·messages 를 import 하지 못한다(ipc 안내 파일).
- `<html lang="ko">` 는 index.html 고정값이다. `shell/useGeneralAttrs.ts`(30줄)가 `data-theme`·`data-chat-font` 를 단다. 일반 항목은 `features/settings/generalStore.ts` 가 들고 있다(`useGeneral`·`setGeneral`, 실패 시 값 그대로).
- Rust: `error.rs:8 include_str!("../../shared/messages.ko.json")` → `catalog()` → `text(key)`(크레이트 전체 공개)·`AppError::message()`(직렬화 `message` 칸·Display·`for_log`). `text` 직접 사용처는 `ai/conn.rs:111 short_name`·`ai/keys.rs:93`·`assets/clipboard.rs:334`·`jobs/select.rs:30` 이다. 치명 대화상자는 `lib.rs:209 platform::fatal_dialog(&err.to_string())`(ko 고정) 하나다.
- 시험: `ui/messages.test.ts`(자리표시 형식) · `error_tests.rs`(코드별 문구 존재·params 일치). **소스를 훑는 시험은 없다** — T14.9 는 새로 만든다.

## 2. 설계 결정 [제안]
| 항목 | 결정 | 포기하는 것 / 되돌리기 |
|---|---|---|
| 화면 언어 상태 | `ui/messages.ts` 안에 둔다: `getLanguage()`·`setLanguage()`·`useLanguage()`(useSyncExternalStore). en 에 없는 키는 ko 로 대체한다. `ui/format.ts` 도 같은 값을 읽는다 | 별도 store 파일을 두지 않는다(30줄 안팎이라). 쉬움 |
| 즉시 전환 | AppFrame 이 `useLanguage()` 를 구독하고 트리를 다시 그린다(리마운트 없음 — memo 0개 [실측 s55-review]) | `key={lang}` 리마운트는 입력을 잃어서 쓰지 않는다. 쉬움 |
| 언어 결정 | shell `useGeneralAttrs` 가 `general.language` + `navigator.language`(`ko` 로 시작하면 ko) → `setLanguage` + `<html lang>`. settings_get 을 받기 전에는 `system` 규칙으로 정한다 | 저장 값이 ko/en 이면 시작 직후 잠깐 다른 언어가 보일 수 있다(테마와 같은 수용) |
| params 키 해석 | `format()` 이 정해 둔 param 이름(provider·status·field·example·card·detail)의 값만 본다. 그 값이 카탈로그에 있는 `L_` 키면 그 언어 문구로 바꾸고, 바꾼 문구 안의 `{x}` 는 같은 params 의 **원래 값**으로 한 번 채운다(재귀 없음). `E_IMAGE_PIXELS.limit` 는 숫자를 받아 ko 만 단위·en 쉼표로 만든다 | 사용자 원문 detail 이 정확히 `L_…` 키 이름과 같으면 번역된다 — 무시할 만한 경우다. 쉬움 |
| Rust 언어 | `error` 에 `Lang{Ko,En}`·`Lang::from_tag`(ko 접두어 규칙 하나)·`Lang::from_arg`(`ko`/`en` 밖 → E_FORMAT field `language`)·`text_in(lang,key)`(en 에 없으면 ko)를 둔다. 두 json 을 함께 include 한다 | error 가 커진다(238 → 약 270줄 [추정]). 새 의존 간선은 없다 |
| 기본 글 명령 | 4개 명령에 인자 `language` 를 받는다. 화면 feature 가 `getLanguage()` 를 ipc 함수 인자로 넘긴다. **TS 를 먼저 바꾼다**(Tauri 는 모르는 인자를 무시하므로 중간 커밋이 깨지지 않는다 [추정 — Tauri 2 인자 역직렬화 동작, 구현 때 확인]) | 공개 IPC 인자 추가. 같은 릴리스 안이라 호환 기간이 필요 없다 |
| core | 언어 글을 갖지 않는다. `copy_name(name, existing, suffix_one, suffix_nth)`·`from_design(id, name, design, &Placeholders)` 로 호출자가 글을 넘긴다 | core 공개 함수의 시그니처가 바뀐다(워크스페이스 안이라 호출자 2곳) |
| 치명 대화상자 | `platform::ui_language() -> Option<String>`(Linux·Unix `LC_ALL`→`LC_MESSAGES`→`LANG`, Windows 사용자 UI 언어). 고르기는 `Lang::from_tag`. 대화상자 글은 `AppError::message_in(lang)` | Windows API 에 windows-sys 기능 `Win32_Globalization` 이 하나 더 든다 [추정] |
| 저장 데이터 | `settings.json general.language` 를 추가한다(없으면 system, formatVersion 그대로). 옛 앱은 모르는 칸을 무시한다 [실측 general.rs from_value] | **되돌리기 어려움 표시 없음** — 칸 추가뿐이고 롤백해도 안전하다 |

대안 A(기각): Rust 가 `settings` 의 언어 칸을 읽어 직접 렌더한다 → ai·assets·projects → settings 간선이 생기고(D3 역방향·새 가로) 명령마다 상태를 읽어야 한다. 얻는 것은 화면 해석 규칙이 없다는 것뿐이다.
대안 B: params 해석 대신 백엔드가 `{code, params}` 와 함께 두 언어 문구를 모두 보낸다 → IPC 크기가 늘고, 화면이 언어를 바꿔도 이미 받은 오류는 다시 만들 수 없다. 단순하지만 F14 "Rust 에 화면용 한국어 없음"을 지키지 못한다.

## 3. 발주 목록
표기: 이름(진행 로그 `progress_impl_<이름>.log`) · 완료 기준 1개 · 수정 파일(시험 포함 ≤5) · T · 선행. 모든 발주 `Spec: F14` + 아래 줄. 시험 파일 수가 예상을 넘으면 `분할 필요`로 돌려받는다.

### 3-0. 문서·키
| # | 이름 | 완료 기준 | 파일 | T | 선행 | Spec 줄 |
|---|---|---|---|---|---|---|
| 0 | s55b-doc-terms (documenter) | ui.md `## 문구` 에 en 용어표(메뉴 7·탭·주요 동작·연결/구독/API 키/무료·오류 문형 `Couldn't …`/`Check …`)와 표기 규칙(문장형 대소문자·복수형 없는 `Items: 3`·자리표시 그대로·ko 대비 길이 1.3배 넘으면 줄임·`한국어`/`English` 자기 언어) | docs/design/ui.md | — | 없음 | 가정 "영어 문구는 … ui.md 의 en 용어표·표기 규칙(먼저 둠)" |
| 1 | s55b-keys-ko (medium) | 5.5b 새 키 전부가 ko 에 있다(§5 목록). 기존 키·값은 바뀌지 않는다(diff 가 추가 줄뿐) | shared/messages.ko.json | — | 없음 | 출력 "문구 원천은 … 두 파일" |
| 2 | s55b-fmt-keyparam | `format()` 의 params 키 해석(§2 규칙)·`E_IMAGE_PIXELS.limit` ko 만 단위(`pixelsText`) 시험 통과, 기존 시험 그대로 | ui/messages.ts · ui/messages.test.ts · ui/format.ts · ui/format.test.ts | T14.5(화면 쪽) | 1 | 출력 "백엔드가 화면으로 보내는 … params(문구 키·id·숫자만)로 … 글자는 화면이" · "만 단위 표기 … 화면이 만든다(Rust 는 숫자만)" |

### 3-1. params 키화 (모듈별, #2 뒤. #3·#5·#8·#10 은 서로 파일이 달라 병렬 가능, #4 는 #3 뒤(run_error.rs), #6·#7 은 #5 뒤(키 상수), #9 는 #4 뒤(화소 규칙))
| # | 이름 | 완료 기준 | 파일 | T | 선행 |
|---|---|---|---|---|---|
| 3 | s55b-ai-run | `UNKNOWN_DETAIL` 두 상수 값 = `L_AI_UNKNOWN_DETAIL`, run.rs:105 provider = Q1 값. run 오류 params 에 한글 0 단언 | ai/run_error.rs · ai/http/classify.rs · ai/run.rs · ai/run_tests.rs | T14.5 | 2 |
| 4 | s55b-ai-pixels | run_error.rs:94 `limit` = 화소 수 숫자 그대로, 단언 갱신 | ai/run_error.rs · ai/run_tests.rs · ai/http/image_tests.rs · jobs/commands_tests.rs | T14.5 | 3 |
| 5 | s55b-ai-keys | KEY_EXAMPLE = `L_EXAMPLE_CHARS_NO_SPACE` + `max`(Q2), keys.rs:93 provider = Q1, model.rs:101 example = `L_AI_MODEL_DEFAULT`, 화면 keyInput.ts 도 같은 키 | ai/keys.rs · ai/keys_tests.rs · ai/model.rs · features/settings/keyInput.ts | T14.5 | 2 |
| 6 | s55b-ai-auth | cli_plan `code_example` → 같은 키 + `max`, provider(cli_plan·cli_logout·openrouter) = Q1 | ai/auth/cli_plan.rs · ai/auth/cli_logout.rs · ai/auth/openrouter.rs · ai/auth/openrouter_tests.rs · ai/auth/cli_login_tests.rs | T14.5 | 5 |
| 7 | s55b-settings-params | settings KEY_EXAMPLE 를 ai 쪽 상수 하나로(settings→ai 는 D3 간선), login_commands·login_session provider = Q1 | settings/commands.rs · settings/login_commands.rs · settings/login_session.rs · settings/commands_tests.rs · settings/login_session_tests.rs | T14.5 | 5 |
| 8 | s55b-jobs-select | E_PROVIDER_UNUSABLE 의 `status` = 상태 키 그대로, provider = Q1. `error::text` import 0 | jobs/select.rs · jobs/select_tests.rs · jobs/conn_e2e_tests.rs | T14.5 | 2 |
| 9 | s55b-assets-params | clipboard `field` = `L_FIELD_ATTACH` 키, `limit` = 숫자, `error::pixels_text` 삭제(호출 0) | assets/clipboard.rs · assets/clipboard_tests.rs · error.rs · error_tests.rs | T14.5 | 4 |
| 10 | s55b-presets-example | `fileNameExample` 에 한글 0(Q3 방식), 화면 표시 ko 는 그대로 `봄세일…` | presets/mod.rs · (presets 시험) · features/presets 의 예시 표시 파일 · 그 시험 | T14.5 | 2, Q3 |

### 3-2. en 번역 (1 뒤. 같은 파일이라 서로 순차지만 3-1 과는 병렬 가능)
| # | 이름 | 완료 기준 | 파일 | 선행 |
|---|---|---|---|---|
| 11 | s55b-en-1 | en 파일을 새로 만들고 공통·오류·필드 키(E_·W_·L_FIELD·L_ROLE·L_KIND·L_ANCHOR·L_ORIENT·L_SIZE·L_OUT·L_COLOR·L_TEXT·L_SCREEN·L_NAV·1~2개짜리 공용 동작 키·L_DEFAULT_·L_LANG_·L_EXAMPLE_)를 번역. 자리표시 같음 | shared/messages.en.json | 0, 1 |
| 12 | s55b-en-2 | L_AI_* 전부 | shared/messages.en.json | 11 |
| 13 | s55b-en-3 | L_SUB·L_CONN·L_SETTINGS·L_GENERAL·L_ABOUT·L_SECTION·L_UPDATE·I_UPDATE·L_AUTH | shared/messages.en.json | 12 |
| 14 | s55b-en-4 | 생성·편집·템플릿(L_EDIT·I_EDIT·I_EDITOR·L_EDITOR·L_GEN·I_GEN·L_ATTACH·I_ATTACH·L_VARIANT·L_RESULT·I_RESULT·L_TPL·I_TPL·L_TEMPLATE·L_LAYERS·I_LAYERS·L_PROPS·I_PROPS·I_SVG·I_IMAGE·I_CLIPBOARD·I_AUTOSAVE·L_SAFE·L_WEIGHT·L_PREVIEW·L_WARN) | shared/messages.en.json | 13 |
| 15 | s55b-en-5 | 남은 키(홈·프로젝트·프리셋·폰트·로고) + **T14.1 시험**(두 파일 키 집합·자리표시 이름 같음) + en 값 한글 0(`L_LANG_KO` 1개 허용) | shared/messages.en.json · ui/catalogs.test.ts(새) | 14 |
번역 발주 Note: ui.md 용어표 준수. reviewer 는 용어 통일·길이·자리표시 일치를 본다(F14 가정).

### 3-3. 언어 상태·설정
| # | 이름 | 완료 기준 | 파일 | T | 선행 | Spec 줄 |
|---|---|---|---|---|---|---|
| 16 | s55b-lang-state | ui 언어 상태(get/set/use), en 우선·없는 키는 ko 대체, 시험 기본 ko 고정, DEV 경고 글 영문 | ui/messages.ts · ui/messages.test.ts · test/setup.ts · ui/CLAUDE.md 는 메인 | T14.3(대체 부분) | 2, 11 | 예외 "en 에 없는 키 → 한국어 문구" · 가정 "시험의 화면 언어 기본은 ko" |
| 17 | s55b-general-lang | `general.language`(system/ko/en, 이상한 값 → system+WARN)·`settings_set_general` 의 language 인자(목록 밖 → E_FORMAT field language)·ipc `General` 타입 | settings/general.rs · settings/general_commands.rs · settings/general_tests.rs · ipc/settings.ts · ipc/ipc.test.ts | T14.2(읽기)·T14.8(일반) | 없음 | 상태 변화 · 무결성 |
| 18 | s55b-shell-lang | system → navigator.language 판정, `setLanguage`·`<html lang>` 적용, 언어 바꾸면 열린 화면·설정 창 글이 즉시 바뀜 | shell/useGeneralAttrs.ts · shell/useGeneralAttrs.test.ts · shell/AppFrame.tsx · shell/language.test.tsx(새 — AppFrame.test 417줄이라 더하지 않음) · index.html(필요할 때만) | T14.2(웹뷰)·T14.3 | 16, 17 | 입력 첫 실행·OS 언어 판정 |
| 19 | s55b-settings-lang-row | 일반 절 `화면 언어` 줄(테마 줄 아래, 같은 모양), 저장 실패 → E_SAVE·이전 언어로 되돌림 | features/settings/GeneralSection.tsx · features/settings/sections.test.tsx | T14.7 | 18 | 화면 · 예외 "설정 저장 실패" |
| 20 | s55b-held-text (Q4 답에 따라) | Q4 범위의 화면 상태 글을 `{code, params}` 보관 → 그릴 때 format | Q4 권장이면 settings/AboutSection.tsx · shell/UpdateBar.tsx · 두 시험 | T14.3 | 18 | 출력 "모든 화면 글이 바뀐다(열린 설정 창 포함)" |

### 3-4. 날짜·숫자·지시문
| # | 이름 | 완료 기준 | 파일 | T | 선행 |
|---|---|---|---|---|---|
| 21 | s55b-fmt-date | `formatDateTime`(저장 시각 그대로, 시간대 변환 없음 — 구성값을 UTC 로 조립해 `timeZone:"UTC"` 로 Intl)·`formatTime`·`formatCount`(쉼표)·`pixelsText`(ko 만 단위·en 쉼표)가 화면 언어를 따른다. 시험은 정확한 글자 대신 구성(연·월·일·오전/오후·AM/PM)으로 단언 | ui/format.ts · ui/format.test.ts | T14.4 | 16 |
| 22 | s55b-fmt-callers | 저장 시각(useAutosave `hhmm` → formatTime)·첨부 크기(쉼표)·N2 grep 으로 찾은 읽기용 개수 표시가 도우미를 쓴다. 해상도·좌표·퍼센트·오류 한계 숫자는 그대로 | editor/useAutosave.ts · editor/autosave.test.ts · generate/Attachments.tsx · generate/Attachments.test.tsx (+1) | T14.4 | 21 |
| 23 | s55b-prompt-lang | prompt.rs:33·edit_prompt.rs:30 문장을 F14 규칙 문장으로 바꿈, 옛 `한국어로 쓴다` 없음 | jobs/prompt.rs · jobs/edit_prompt.rs · jobs/prompt_tests.rs · jobs/edit_prompt_tests.rs | T14.6 | 없음 |

### 3-5. Rust 두 언어·저장 기본 글
| # | 이름 | 완료 기준 | 파일 | T | 선행 |
|---|---|---|---|---|---|
| 24 | s55b-error-lang | error 가 두 json 을 include 하고 `Lang`·`from_tag`·`from_arg`·`text_in`·`message_in` 을 둔다(en 없으면 ko). render 도 화면과 같은 키 해석(Q7) | error.rs · error_tests.rs | T14.2(규칙)·T14.8(공통) | 15 |
| 25 | s55b-default-ts-a | `presets.duplicate(id, language)`·`templates.save(name, design, language)` 와 호출처가 `getLanguage()` 를 넘김 | ipc/presets.ts · ipc/templates.ts · presets/PresetsScreen.tsx · editor/SaveTemplateDialog.tsx · ipc/ipc.files.test.ts | T14.10(인자) | 16 |
| 26 | s55b-default-ts-b | `projects.create(request, language)` + ResultGallery | ipc/projects.ts · generate/ResultGallery.tsx · ipc/ipc.projects.test.ts · (generate 시험 1) | T14.10 | 16 |
| 27 | s55b-default-ts-c | `assets.paste(remaining, nextIndex, language)` + Attachments | ipc/assets.ts · generate/Attachments.tsx · ipc/ipc.files.test.ts · generate/Attachments.test.tsx | T14.10 | 22, 25(같은 시험 파일) |
| 28 | s55b-presets-copy | core `copy_name` 이 접미사를 인자로 받고, presets_duplicate language 인자(밖 → E_FORMAT)로 ko ` 복사본`/en 문구 | crates/core/src/preset.rs · presets/store.rs · presets/mod.rs · projects/manage_tests.rs·store_tests.rs 중 `복사본` 단언(있으면) | T14.8·T14.10 | 24, 25 |
| 29 | s55b-templates-placeholder | core `from_design` 이 자리표시 표를 인자로 받고, templates_save language 인자로 6종 | crates/core/src/template.rs · templates/store.rs · templates/mod.rs · templates/store_tests.rs | T14.8·T14.10 | 24, 25 |
| 30 | s55b-projects-name | projects_create language 인자, 빈 프롬프트 → `L_DEFAULT_PROJECT` 그 언어 | projects/create.rs · projects/commands.rs · projects/commands_tests.rs | T14.8·T14.10 | 24, 26 |
| 31 | s55b-assets-pasted | assets_paste language 인자, `PASTED_NAME` 삭제 → `L_DEFAULT_PASTED` 그 언어. clipboard.rs 350줄 넘지 않음 | assets/mod.rs · assets/clipboard.rs · assets/clipboard_tests.rs | T14.8·T14.10 | 24, 27, 9 |
| 32 | s55b-builtin-names | 내장 템플릿 10종 이름 = 문구 키(Q5), 화면 TemplateGallery·VariantCard 가 그 언어로 표시, 10종 키 존재 시험 | resources/templates/builtin.json · templates/builtin.rs(시험) · generate/TemplateGallery.tsx · generate/VariantCard.tsx · generate 시험 1 | T14.9 대상 밖 견본 글 그대로 | 15 |

### 3-6. 예외 두 곳·마무리
| # | 이름 | 완료 기준 | 파일 | T | 선행 |
|---|---|---|---|---|---|
| 33 | s55b-fatal-lang | 치명 대화상자가 OS 언어(Linux env 순서·Windows UI 언어)로 E_DATA_DIR 을 고름. 판정 함수 시험(Unix env 모의) | platform/mod.rs · platform/other.rs · platform/windows.rs · lib.rs · Cargo.toml(windows-sys 기능, Q9) | T14.2(platform) | 24 |
| 34 | s55b-auth-page | 루프백 완료 페이지가 `L_AUTH_DONE_PAGE` ko·en 두 문단(`<p lang>`)을 한 장에 | ai/auth/loopback.rs · ai/auth/loopback_tests.rs | T14.5(페이지) | 24 |
| 35 | s55b-hangul-zero | **T14.9**: TS·Rust 운영 코드 한글 리터럴 0(허용 = jobs/prompt.rs·edit_prompt.rs, 주석·시험·`#[cfg(test)]`·`crates/*/tests`·로그 매크로·`with_cause` 인자·속성 `#[…]`(Q8) 제외). store_fs.rs:152 로그 글 영문화 | src/test/hangulLiterals.test.ts(새) · src/test/literalScan.ts(새, 시험 전용) · projects/store_fs.rs · ai/http/mod.rs(Q8 이 영문화면) | T14.9 | 전부 |

발주 수: 0~35 = 36건(문서 1, 구현 35, 그중 #20 은 Q4 답에 달림, #10 은 Q3 방식에 달림).
병렬 묶음 [제안]: (3·5·8·10 + 11) → (4·6 + 12) → (7·9 + 13·17·23) → … 같은 파일(`run_error.rs`·`messages.en.json`·`ipc.files.test.ts`·`clipboard.rs`)은 순차로 한다.

## 4. 줄 수·경계·안내 파일
### 4-1. 350줄을 넘을 위험 [실측 wc, 인라인 시험 앞 줄/전체]
| 파일 | 지금 | 건드리는 발주 | 판단 |
|---|---|---|---|
| assets/clipboard.rs | 342/346 | 9·31 | **높음** — 두 발주 모두 줄 수를 늘리지 않게 한다(상수 삭제 ↔ 인자 추가). 넘으면 `분할 필요`. 그때는 이름 만들기를 assets/mod.rs 로 올리지 않는다(mod.rs 329/333) |
| assets/mod.rs | 329/333 | 31(language 인자 파싱 +3) | 중간 |
| ai/auth/loopback.rs | 312/316 | 34(+5) | 낮음 |
| presets/mod.rs | 310 | 10·28(+~8) | 낮음 |
| platform/mod.rs | 244/336 | 33(+6, 전체 약 342) | 중간 — 인라인 시험 포함 전체가 상한에 가깝다 |
| lib.rs | 289 (`setup` 57줄 > 함수 50, 기존) | 33(+2) | 낮음 — setup 은 건드리지 않고 abort_data_dir 만 |
| jobs/prompt.rs | 278/282 | 23(문장 교체 ±0) | 낮음 |
| error.rs | 235/239 | 9(−15)·24(+40) | 낮음 |
| shell/AppFrame.test.tsx | 417(시험 500) | 18 은 새 시험 파일로 | 피함 |
| TS 운영 | Attachments 305 · SubCard 304 | 22·27(±0~3) | 낮음 |

### 4-2. 경계 변경
- D3 새 간선 0 [실측 — 쓰는 것은 모두 `error`(기반)·`platform`(boot 만)]. settings → ai(KEY_EXAMPLE 공유)는 이미 있는 간선이다.
- 화면 의존: ui 가 `messages.en.json` 을 읽는다(ui 허용 목록 갱신). ipc 는 그대로(언어는 인자로 받음). format.ts → messages.ts 는 같은 모듈 안이다.
- 공개 계약 변경(같은 릴리스 안 IPC, 호환 기간 없음): `settings_set_general`·`projects_create`·`assets_paste`·`presets_duplicate`·`templates_save` 에 `language` 인자 / 오류 params 값이 글에서 키로 / builtin `name` 이 키로(Q5) / core `copy_name`·`from_design` 시그니처.
- 저장 데이터: `general.language` 추가뿐(칸 추가, 옛 앱은 무시). chat.json·프로젝트·프리셋 형식은 바뀌지 않는다.

### 4-3. 안내 파일 갱신이 필요한 폴더 (메인 작성)
app/(문구 두 파일·"화면 문구는 한국어" 줄) · app/src-tauri/(치명 대화상자 언어·error 두 json) · app/src/ui/(언어 상태·en import·format 도우미) · app/src/shell/(언어 적용·html lang) · app/src/ipc/(language 인자 5곳) · features/settings/(일반 절 언어 줄) · features/generate/(템플릿 이름 표시·크기 쉼표) · features/editor/(저장 시각) · features/presets/(복제 인자·파일명 예시) · src-tauri/src/ai/(params 키 규칙·KEY_EXAMPLE) · ai/http/(UNKNOWN_DETAIL 키) · ai/auth/(완료 페이지 두 언어) · jobs/(select status 키·지시문 문장) · settings/(general.language) · assets/(`pixels_text` 의존 삭제·붙여넣은 이름 인자) · presets/ · projects/ · templates/(builtin 이름 키) · crates/core/(언어 글 없음·인자 규칙). 설계 문서: baseline.md D6(오류 params 는 키·id·숫자) · D3 표 error 행(두 카탈로그·Lang).

## 5. 새 ko 키 목록 (#1, 이름은 [제안])
`L_AI_UNKNOWN_DETAIL` 알 수 없는 오류 · `L_EXAMPLE_CHARS_NO_SPACE` 1~{max}자, 공백 없이 · `L_GENERAL_LANGUAGE` 화면 언어 · `L_LANG_SYSTEM` 시스템 설정 · `L_LANG_KO` 한국어 · `L_LANG_EN` English · `L_DEFAULT_PROJECT` 새 프로젝트 · `L_DEFAULT_PASTED` 붙여넣은 이미지 {n} · `L_DEFAULT_COPY` " 복사본" · `L_DEFAULT_COPY_N` " 복사본 {n}" · `L_DEFAULT_TEXT_{TITLE,SUBTITLE,BODY,PRICE,REQUIRED,TEXT}` 6개 · `L_TPL_BUILTIN_{SALE,NEW,EVENT,FLOOR,BRAND}_{PORTRAIT,LANDSCAPE}` 10개(Q5) · `L_AUTH_DONE_PAGE` popEditor 로 돌아가세요. 이 창은 닫아도 됩니다. · `L_PRESET_EXAMPLE_PROJECT` 봄세일(Q3 권장일 때). 합계 약 27개 → 번역 대상 456 + 27 = 약 483키.
값은 지금 Rust·TS 리터럴과 글자가 같아야 한다(F14 불변 "ko 문구 값"). `L_LANG_KO` 는 en 파일에서도 `한국어`(T14.9 허용 1개).

## 6. 손대지 않아도 되는 것
- `ProviderRef.name`(이벤트·chat.json 저장 이름) — 상표 이름이고 한글이 없다. 바꾸면 저장 데이터 뜻이 달라진다
- AI 지시문 본문(한국어 한 벌 유지, 문장 1개만) · 내장 템플릿 견본 글·썸네일 · builtin.json 의 이름 밖 칸
- usage/view.ts `spanText` 구조(이미 키) · connText 동적 키 조립(키 집합 비교로 잡힘) · 문구 표(ORIENT_KEY 등)
- D3 모듈 경계·ai 하위 폴더 배치 · ipc 손 DTO 방식 · `AppError` 직렬화 모양(Q6 권장 유지)
- http 방언 4파일(`UNKNOWN_DETAIL` 상수를 이름으로 쓰므로 값만 바뀜) · http 시험(상수 비교)

## 7. 열린 질문
결정(2026-12-15): Q4 = 권장안(설정 창 안·업데이트 줄만 즉시, 나머지는 다음 동작 때 — 사용자 확정, F14 출력 줄 예외 추가) · Q1 `L_CONN_<ID>` 키 · Q2 `{max}` params 한 번 채움 · Q3 고정 토큰 + 화면이 키로 · Q5 builtin.json `name` 을 키로 · Q6 `message` 칸 유지 · Q7 render 도 키 해석 · Q8 속성 `#[…]` 셈에서 뺌 · Q9 `Win32_Globalization` 추가 · Q10 인자 이름 `language` (Q4 외 메인 결정)
| # | 질문 | 권장 | 선택지 | 누가 |
|---|---|---|---|---|
| Q1 | 오류 params `provider` 를 무엇으로 | `L_CONN_<ID>` **키**(화면 공통 해석 규칙 하나로 끝남, T14.5 를 기계적으로 단언 가능) | 키 / 연결 id + 화면이 `provider` 만 특별 매핑 / 상표 이름 그대로 두고 F14 에 예외 한 줄(발주 −0, 시험 문구 그대로) | 메인(셋째 안이면 사용자) |
| Q2 | 예시 문구 안의 숫자(`1~{max}자`) | 키 문구의 `{max}` 를 같은 params 의 `max` 로 한 번 채움(E_FORMAT 에 선택 param `max`, error_tests 의 선언 비교에 선택 param 허용) | 이 안 / 숫자를 문구에 박음(limits 단일 원천과 어긋남) / 화면이 limits.json 으로 채움 | 메인 |
| Q3 | presets_validate 파일명 예시 `봄세일` | 백엔드가 예시 프로젝트 자리를 고정 토큰으로 렌더하고, 화면이 `L_PRESET_EXAMPLE_PROJECT` 로 바꿈(입력 추가 없음) | 이 안 / presets_validate 에 language 인자(F 에 없는 입력 → 사용자 확인) / 언어 중립 예시 `Sale`(F3 예시 글이 바뀜 → 사용자) | 메인 |
| Q4 | 화면 상태에 든 글 23곳(15파일) — 언어 전환 때 | 설정 창 안(AboutSection 2)·업데이트 줄(UpdateBar 1)만 고치고, 나머지 폼·대화상자 오류 글은 다음 동작까지 옛 언어를 허용(F14 예외 한 줄) | 이 안(+1 발주) / 23곳 모두(+3~4 발주) / 아무것도 안 함(설정 창 안 글이 안 바뀌어 T14.3 실패 위험) | **사용자**(F 문구 해석) |
| Q5 | 내장 템플릿 이름 키화 방식 | builtin.json `name` = 키, 화면 `templateLabel` 이 `builtin-` id 면 format | 이 안 / json 은 그대로 두고 화면이 id 로 키 조립(백엔드가 한국어 이름을 계속 보냄) / templates_list 에 language 인자(F 밖 입력) | 메인 |
| Q6 | `AppError` 직렬화 `message` 칸(ko 문구, 화면 표시 0곳) | 유지(진단용, T14.5 는 params 만 봄) | 유지 / 칸 제거(ipc isAppError·시험 수정 +1 발주) / 코드 문자열로 채움 | 메인 |
| Q7 | Rust `render` 도 키 param 을 해석할지(로그·치명 대화상자 가독성) | 함께(#24, 화면과 같은 규칙 — 지금 주석이 "error.rs render 와 같은 규칙"이라고 적혀 있음) | 함께 / 로그는 키 그대로 | 메인 |
| Q8 | T14.9 에서 속성 `#[…]` 안 글자 | 셈에서 뺌(lint 사유는 화면이 아님) | 뺌 / ai/http/mod.rs:17 사유를 영문으로 | 메인 |
| Q9 | Windows UI 언어 API 기능 추가(`Win32_Globalization`, 같은 크레이트) | 추가 | 추가 / `LANG` 등 env 만 보기(Windows 에선 보통 비어 있어 늘 English) | 메인 |
| Q10 | 명령 인자 이름 | `language`(E_FORMAT field 와 같음) | `language` / `lang` | 메인 |

## 8. 확인 못 한 것
- 빌드·시험을 돌리지 않았다. 발주별 시험 파일 목록은 한국어 글자 grep 기준이다 [추정]. 더 많으면 implementer 가 `분할 필요`로 돌려준다
- Tauri 2 가 모르는 명령 인자를 무시하는지(TS 먼저 순서의 전제) [모름 — 구현 때 확인. 안 되면 TS·Rust 를 한 발주로 묶고 파일 수 때문에 나눔]
- Windows 사용자 UI 언어 API 이름·필요 기능, Windows 빌드 확인 방법(Linux 에서 교차 clippy 가능 여부) [모름]
- 읽기용 개수 표시(`{n}` 중 쉼표 대상) 전체 목록 [모름 — #22 가 찾음]
- 내장 템플릿 이름이 키가 될 때 사용자 템플릿 이름 중복 검사(`validate_preset_name_unique`)가 내장 이름과 겹침을 더는 못 막는지 [모름 — 지금 내장과 비교하는지 안 봄]
- 웹뷰 두 종(WebView2·WebKitGTK)의 `Intl` ko 날짜 글자가 `2026. 12. 15. 오후 3:04` 와 같은지 [모름 — 단계 7 실측, 시험은 구성으로 단언]
- `folder-check.py` 결과는 발주에 없어 쓰지 않았다
