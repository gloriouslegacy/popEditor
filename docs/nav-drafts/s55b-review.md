# 단계 5.5b 끝 구조 점검 — 화면 언어 ko·en (F14) (초안, architect 2026-12-15)

> 범위: 커밋 `36a9160..dc60a3d`(53건) · 근거: docs/structure.md · docs/design/baseline.md D3 · docs/nav-drafts/s55b-structure.md · 명세 F14 · 모듈 안내 파일 · 코드 실측(wc, grep, 스크래치 스크립트: 인라인 시험 앞 줄 수, `crate::` 간선, 함수 길이, 안내 파일 표 ↔ 파일 비교) · `folder-check.py`
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드·안내 파일은 고치지 않았다. 빌드·시험은 돌리지 않았다.

## 0. 결론
- **D3 경계는 5.5b 로 바뀌지 않았다** [실측]. error 는 크레이트 안 모듈을 import 하지 않고, core·render 에 화면 언어 판정이 없고, ipc 는 ui·react·문구 파일을 import 하지 않고, features 끼리는 `index.ts` 로만 부른다.
- 줄 수: 운영 줄(첫 인라인 시험 앞)이 350 을 넘는 파일은 0개다. 330 이상은 9개다. 시험 포함 상한 500 에 닿은 파일은 `presets/store.rs` 500 하나, 480 이상은 4개다 [실측]. 함수 상한을 넘는 것은 5개이고 모두 5.5b 전부터 있던 것이다 [실측 — 36a9160 판과 비교].
- **가장 비싼 문제**: 설계 문서(baseline D3·D6, structure.md)와 `app/CLAUDE.md` 에 F14 가 반영되지 않았다. 5.6 구조안과 새 문구 발주가 낡은 원천("문구는 ko 한 파일", D3 표에 없는 간선 2개)을 보고 결정하게 된다 [실측].
- 원천 중복: 9건을 찾았다. 모두 지금 값은 같다. 어긋나도 시험이 못 잡는 것은 `{p}`·KEY_PARAMS·from_tag 세 건이다 → 공유 고정값 시험 하나로 묶는 것을 권한다(나중).
- 5.6 전에 꼭 할 것: 4건(문서 1·안내 파일 1(메인)·jobs `prepare` 함수 분할 1·인라인 시험 분리 1). 나머지는 트리거를 붙여 나중으로 미룬다.

## 1. 줄 수 [실측 — wc·스크래치 스크립트, 인라인 시험 = 첫 `#[cfg(test)] mod x {` 앞까지]
기준: 지금 쓰는 해석(s55b §4-1 과 같음) = 운영 줄 ≤350 · 파일 전체 ≤500(folder-check 와 같음) · 시험 파일 ≤500. 해석을 고정할지는 질문 Q1.

### 1-1. 운영 줄 ≥330 (Rust·TS·CSS. TS·CSS 는 해당 없음 — TS 운영 최대 Attachments.tsx 306)
| 파일 | 운영/전체 | 5.5b 증감(전체) | 판단 |
|---|---|---|---|
| ai/http/client.rs | 345/348 | ±0 | 근접 — 바뀔 계기 없음, 유지 |
| assets/mod.rs | 343/346 | 332→346 | **근접** — V2 새 입력 종류 하나(`mod`+IMPORTERS+ALLOWED 3줄)면 넘는다 → §5 S4 |
| assets/clipboard.rs | 342/345 | ±0 | **근접(알려진 부채)** — 클립보드 실기 확인 뒤 고칠 일이 생기면 넘는다 → §5 S5 |
| ai/auth/loopback.rs | 340/343 | 315→343(#34 완료 페이지) | 근접 — 로그인 흐름 변경 때 나눔 |
| crates/render/src/layout.rs | 343 | ±0 | 근접 — 출력 단계(F9) 때 |
| projects/store.rs | 337/340 | ±0 | 근접 |
| ai/auth/cli_login.rs | 335/338 | ±0 | 근접 |

### 1-2. 인라인 시험 포함 전체 >350 (운영 줄은 모두 ≤300)
| 파일 | 운영/전체 | 비고 |
|---|---|---|
| presets/store.rs | 248/**500** | **상한 도달**(488→500, #28). 한 줄만 더해도 위반. 안내 파일이 "늘릴 때 store_tests.rs 분리"라고 적어 둠 → §5 S1 |
| fonts/store.rs | 296/492 | 480 이상 → §5 S6 |
| smoke.rs | 295/471 | 단계 7 스모크 계약 변경 때 |
| crates/render/src/svg_clean.rs · svg_limits.rs | 241/465 · 242/446 | 유지 |
| crates/core/src/validate.rs · storage/assets.rs | 221/437 · 199/430 | 유지 |
| crates/core/src/validate_design.rs · presets/logos.rs | 169/393 · 240/392 | 유지 |
| crates/core/src/conform.rs | 130/386 | 알려진 부채(core 안내가 "conform_tests.rs 로" 라고 적음) → §5 S6 |
| crates/core/src/history.rs | 133/366 | 유지 |
| platform/other.rs | 134/350 | 알려진 부채(322→350, #33). 안내가 "350줄 — 더하면 나눔" → §5 S1 |
| crates/core/src/refit.rs | 161/350 | 유지 |

### 1-3. 시험 파일 ≥480
`ai/http/image_tests.rs` 494 · `projects/edit_tests.rs` 494 · `ai/auth/cli_login_tests.rs` 493(487→493) — 미리 나누지 않는다. 그 모듈 발주 Note 에 "새 시험은 새 `_tests.rs` 파일에"를 넣는다 [제안]. 5.6 이 건드릴 jobs 시험은 conn_e2e 473·generate 468·commands 465·commands_edit 451이다 → 5.6 발주의 새 시험은 새 파일(예: `skill_tests.rs`)에 둔다.

### 1-4. 함수 길이 (상한 50, 컴포넌트 80) — 모두 기존 [실측 — 36a9160 판과 같은 길이]
`jobs/generate.rs:144 prepare` 69 (**5.6 이 여기에 스킬 본문 넣기를 더함** → §5 S3) · `features/generate/Attachments.tsx:223 Attachments` 84 · `features/presets/PresetsScreen.tsx:10 usePresets` 55 · `lib.rs:70 commands` 55(명령 목록 매크로) · `lib.rs:127 setup` 55. 대략적인 괄호 세기라 경계 오차가 있다 [추정 ±2].

### 1-5. folder-check (2026-12-15) [실측]
500 초과 0 · 안내 파일 줄 수 초과 0 · 안내 없는 모듈 0. 그러나 "구조 위반 27"은 모두 "하위 CLAUDE.md(상위 모듈 …)"이다. 이는 의도한 모듈 안내 계층(structure.md)을 도구가 위반으로 센 것이다 → Q2. docs 루트 위반 2(`docs/.nojekyll`·`docs/third-party-notices.md`) [모름 — 둔 이유를 확인하지 않음].

## 2. 의존 방향 [실측]
| 규칙 | 결과 | 근거 |
|---|---|---|
| ipc → ui·features·shell·react·문구 json 금지 | 위반 0 | `grep` ipc 운영 파일 import |
| ui 허용(react·messages.ko/en.json) 밖 import | 0(같은 폴더 `./format`↔`./messages` 만, 함수 안 호출로 순환 회피) | ui/messages.ts:2-4 |
| `@tauri-apps/*` 를 ipc 밖에서 사용 | 0(시험 모의 제외) | grep |
| features 끼리 내부 파일 import | 0 — editor→generate·settings, generate→settings, home→projects 모두 `index` | grep `../<feature>` |
| core·render 에 화면 언어 판정 | 0(`render/font_info.rs:86` 은 폰트 이름표 언어 — 화면 언어 아님) | grep `Lang\|"ko"\|language` |
| error 가 크레이트 안 모듈 import | 0(std·`log` 만) | error.rs:4-5 |
| ai/http·auth·usage → storage·settings·jobs·tauri | 0, ai/http 의 `#[cfg]` 0 | grep |
| 앱 크레이트 `crate::<모듈>` 간선 ↔ D3 표 | **표에 없는 운영 간선 2개(둘 다 5.5b 전부터)**: `assets → platform`(pdf.rs:14·pdfium.rs:12·pdf_child.rs:18, 2026-12-09~ — assets 안내 파일에는 적혀 있음) · `jobs → logging`(`logging::job_scope`, commands.rs:17·commands_edit.rs:24, 2026-12-09~ — jobs 안내 파일에도 없음) | 스크래치 스크립트(`crate::x` 를 D3 허용 표와 비교) |

판단: 두 간선 모두 바깥 쪽 기반 모듈(platform·logging)로 향해서 방향은 맞다(D3 "I/O 는 platform 경유"). **문서만** 고친다 → §6 K1.

## 3. 원천 중복 (같은 규칙이 두 곳 이상)
| # | 규칙 | 위치 | 어긋날 때 | 시험이 잡나 | 권고 |
|---|---|---|---|---|---|
| D1 | 파일명 예시의 프로젝트 자리 토큰 `{p}` | presets/mod.rs:30 ↔ features/presets/FormFields.tsx:81 | 화면에 `{p}` 가 그대로 보임 | 아니오 — Rust 시험(store.rs:423)과 화면 시험이 각자의 상수만 봄 [실측] | **유지 + 짝 고정값**(나중 S7): `shared/fixtures/` 에 토큰 한 줄, 두 시험이 읽음. 상수를 shared JSON 으로 옮기는 것은 과함 |
| D2 | 키 param 6개 이름 + "L_ 키면 그 언어 문구, 안의 `{x}` 한 번 채움" | error.rs:12·`resolve_params` ↔ ui/messages.ts:38·`resolveParams` | 새 키 param 을 한쪽에만 더하면 로그·치명 대화상자와 화면 글이 다름 | 아니오 [실측 — KEY_PARAMS 를 쓰는 시험 없음] | **모음(시험으로)**(나중 S7): 공유 고정값 `shared/fixtures/i18n/`(code·params → ko·en 결과)를 error_tests·messages.test 가 함께 읽음. 참고: 자리표시 매칭이 다르다 — TS `\{[A-Za-z_]\w*\}`, Rust 는 `{` ~ `}` 사이 아무 글자 [실측]. 지금 두 카탈로그의 `{…}` 는 모두 식별자라 결과가 같다 [실측 grep] |
| D3 | OS 언어 태그 → ko/en(`ko` 접두어, 대소문자 구분) | error.rs:26 `Lang::from_tag` ↔ shell/useGeneralAttrs.ts:9 `pickLanguage` | 웹뷰 화면과 치명 대화상자 언어가 다름 | 각자 시험만 있음 | **유지 + 같은 고정값 표**(S7 에 묶음). 한 줄 규칙이라 코드는 모으지 않는다 |
| D4 | 없는 키 대체 순서(현재 언어 → ko → 키) | error.rs `lookup`·`text_in` ↔ ui/messages.ts `lookup` | 대체 글이 다름 | 각자 | S7 고정값에 한 줄 |
| D5 | 기본 템플릿 판정 | generate/TemplateGallery.tsx:31(`t.builtin` — 백엔드 `is_builtin`) ↔ generate/VariantCard.tsx:43(`templateId.startsWith("builtin-")`) ↔ templates/builtin.rs:5 `ID_PREFIX` | 접두어를 바꾸면 카드만 키 이름이 그대로 보임 | 아니오 | **모음**(나중 S8): generate 안 도우미 하나(`templateLabel(id, name)`)를 두 컴포넌트가 씀. `builtin-` 접두어는 저장 데이터 계약(domain gen Template 주석)이라 TS 가 아는 것은 허용 |
| D6 | `UNKNOWN_DETAIL` = `L_AI_UNKNOWN_DETAIL` 상수 두 벌 | ai/run_error.rs:5 ↔ ai/http/classify.rs:8 | 키 이름을 바꾸면 한쪽은 코드 글자가 보임 | 부분(각 시험이 자기 상수와 비교) | **모음**(나중 S8): ai/http 는 ai 의 하위라 run_error 쪽 하나를 `pub(super)` 로 공유 |
| D7 | 연결 id → `L_CONN_<ID>` 키 조립 | features/settings/connText.ts:8 `connName` ↔ settings/usage/UsageSettings.tsx:96 직접 조립 | 키 이름 규칙이 바뀌면 사용량 설정만 어긋남 | 키 집합 비교(T14.1)는 키 존재만 봄 | **모음**(나중 S8, 1파일 — 메모의 "usage/ L_CONN 조립") |
| D8 | 언어 값 목록 `ko`/`en`(+`system`) | error `Lang::from_arg` · settings/general.rs `Language` · ipc 4파일 리터럴 합 + settings.ts General · ui `Language` · GeneralSection 선택지 | 세 번째 언어 추가 때 7~8곳 | — | **유지** — C15 가 두 언어로 확정했고 V 항목이 아님. 도입 조건: 언어를 더하는 요구사항이 생기면 목록 단일 원천 |
| D9 | 확장자 판정 | assets/mod.rs `import` ↔ assets/clipboard.rs | (5.5b 전부터, assets 안내 "남은 일") | — | 유지 — S5 때 함께 볼 것 |

5.5b 가 없앤 중복 [실측]: `KEY_EXAMPLE` 세 벌 → ai/keys.rs:14 한 곳 · `pixels_text`(Rust) 삭제 → 화면 `pixelsText` 한 곳.

## 4. 안내 파일·설계 문서와 코드 불일치 (고칠 내용만, 메인 작성)
| 파일 | 지금 | 코드 실제 | 고칠 내용 | 중요도 |
|---|---|---|---|---|
| app/CLAUDE.md | "`shared/messages.ko.json` 단일 원천 — 문구 추가는 여기만" · "화면 문구는 한국어" | 문구 원천 두 파일(키 집합·순서 같음, T14.1) | 공개 진입점 줄 → `messages.{ko,en}.json`(새 키는 두 파일 같은 자리, en 한글 0) · 규칙 줄 → "화면 문구는 한국어·English(F14), 운영 코드 한글 리터럴 0(T14.9)" | **높음** — 5.6 새 키 발주가 이 파일을 먼저 읽음 |
| docs/design/baseline.md D3 | error 행 "AppError·코드·메시지 카탈로그 조회" · assets 의존에 platform 없음 · jobs 의존에 logging 없음 | error 가 두 카탈로그·`Lang`·`text_in`·`message_in`·키 param 해석 · assets→platform · jobs→logging | error 행 역할·"수정되는 때(문구 추가 = 두 파일)" · assets·jobs 의존 칸 · D6 에 "오류 params 는 문구 키·id·숫자만(F14)" | **높음**(s55b §4-3 이 예고했지만 반영 안 됨) |
| docs/structure.md | `app/shared/` 가 ko 한 파일 · ui 역할에 언어 상태 없음 · error 에 Lang 없음 · assets 의존에 platform·redact 없음 · jobs 의존에 logging 없음 | 위와 같음 | 해당 줄 갱신 | 높음 |
| app/src/ipc/CLAUDE.md | 금지에 `shared/messages.ko.json` 만 | en 파일도 금지 대상 | `shared/messages.*.json` 으로 | 낮음 |
| app/src/features/editor/CLAUDE.md | F14 언급 0 | SaveTemplateDialog 가 `getLanguage()` 를 넘김, useAutosave 가 `formatTime` 씀(#22·#25) | 파일 표 두 칸에 한 구절씩 | 낮음 |
| app/src-tauri/CLAUDE.md | "other.rs(Unix 공통, 350줄 — 더하면 나눔)" | S1 뒤 줄 수가 바뀜 | S1 수용 때 함께 | 낮음 |
| app/src-tauri/src/jobs/CLAUDE.md | 나가는 것에 logging 없음 | `logging::job_scope` | "logging(`job_scope`)" 추가 | 낮음 |
| presets·core CLAUDE.md | "store_tests.rs 분리 예정"·"conform_tests.rs 로" | 아직 인라인 | S1·S6 수용 때 파일 표 갱신 | 낮음 |
| features/settings·ai/usage·ai/auth·render CLAUDE.md | 파일 표에 `settings.logic.test.ts` · `codex_account_tests.rs` · auth `mod.rs` · render `tests/image_fit_meta.rs`·`layout_golden.rs` 없음, render 는 아직 없는 `scene.rs·raster.rs·pdf.rs` 행(단계 4~6 예정) | — | 다음 그 모듈 갱신 때 | 낮음 |
| jobs/generate.rs:214 주석 | "error.rs 350줄" | error.rs 296 | 코드 주석이라 S3 발주 때 함께 | 낮음 |

공개 진입점 확인 [실측]: ipc `presets.duplicate(id, language)`·`templates.save(name, design, language)`·`projects.create(request, language)`·`assets.paste(remaining, nextIndex, language)` 는 안내 파일과 같다. Rust 네 명령의 `Lang::from_arg` 위치(clipboard.rs:100·presets/store.rs:224·templates/store.rs:160·projects/create.rs:51)는 각 안내 파일의 "나가는 것: error(`Lang::from_arg`·`text_in`)"과 같다.

## 5. 분할안 (발주 단위: 수정 파일 ≤5, 완료 기준 1)
공통 Note: "주석 처리한 코드·안 쓰는 코드·불필요한 주석을 남기지 않는다" · "참고한 외부 앱 이름·출처를 코드·주석·커밋에 쓰지 않는다" · "동시 발주 땐 바꾼 파일만 rustfmt". 시험 이동은 `#[cfg(test)] #[path = "<x>_tests.rs"] <같은 가시성> mod tests;` — 다른 파일의 `…::store::tests::…` 경로가 그대로 남는다(presets/input.rs:129·logos.rs:249, fonts/mod.rs:198·layout_tests.rs:8 이 씀) [실측]. T14.9 스캐너의 `testModuleFiles` 가 `#[path]` 를 시험 파일로 인식한다(hangulLiterals.test.ts:98-107) [실측].

| # | 이름 | 완료 기준 | 수정 파일 | effort | 시기 |
|---|---|---|---|---|---|
| S1 | s56pre-inline-tests-a | presets/store.rs·platform/other.rs 의 인라인 `mod tests` 를 `store_tests.rs`·`other_tests.rs` 로 옮김(본문 그대로). store.rs ≤260·other.rs ≤215, `cargo test --workspace` 시험 수 그대로(1091), `npm test` T14.9 통과. other.rs 의 `#[cfg(test)] mod cred`(시험용 키링 대역)는 cfg 분기 구현이라 남김 | presets/store.rs · presets/store_tests.rs(새) · platform/other.rs · platform/other_tests.rs(새) | medium | **꼭** |
| S2 | (메인) 안내 파일 갱신 | §4 표의 app/CLAUDE.md·ipc·editor·jobs·src-tauri(S1 반영) | 안내 파일 5개(메인 Write 전체 재작성) | — | **꼭** |
| S3 | s56pre-jobs-prepare | `jobs/generate.rs` `prepare` ≤50줄: 요청 검사(개수 범위·choice 의 연결 id, 지금 146~156)를 `check_request`, 실행 choice 고르기(158~170)를 `resolve_choice` 로 뗌. 동작·오류 코드·로그 줄 그대로, jobs 시험 그대로 통과. 214줄 주석의 "error.rs 350줄"을 지금 사실로 | jobs/generate.rs | high(기본) | **꼭**(5.6 첫 발주로 묶어도 됨) |
| S4 | s5x-assets-tmp | `TmpAssets`(구조체·impl, mod.rs 75~160 근처)를 `assets/tmp.rs` 로. 밖 경로 `assets::TmpAssets` 그대로(`pub(crate) use`), mod.rs ≤260 | assets/mod.rs · assets/tmp.rs(새) · (필요하면) import_tests.rs | medium | 나중 — 트리거: V2 새 입력 종류 또는 assets/mod.rs 다음 변경 전 |
| S5 | s5x-clip-image | clipboard.rs 의 비트맵 → 파일 바이트(`from_image`·`encode_png`·`encode_jpg`, 268~343)를 `assets/clip_image.rs` 로. clipboard.rs ≤280, clipboard_tests.rs ≤480(인코딩 시험이 있으면 `clip_image_tests.rs` 로), `assets_paste` 동작 불변 | assets/clipboard.rs · assets/clip_image.rs(새) · assets/mod.rs(`mod` 1줄 — S4 뒤) · assets/clipboard_tests.rs · assets/clip_image_tests.rs(새) | high | 나중 — 트리거: 클립보드 실기 확인에서 수정이 생기면 그 발주 전(S4 다음) |
| S6 | s5x-inline-tests-b | core/conform.rs·fonts/store.rs 인라인 시험을 `conform_tests.rs`·`store_tests.rs` 로(fonts 는 `pub(super) mod tests` 유지). 시험 수 그대로 | crates/core/src/conform.rs · conform_tests.rs(새) · fonts/store.rs · fonts/store_tests.rs(새) | medium | 나중 — 트리거: 그 파일 다음 수정 전 |
| S7 | s5x-i18n-fixture | `shared/fixtures/i18n/`(새) 고정값 하나 — ① 태그 → 언어 표(`ko-KR`·`ko`·`en-US`·`""`·`KO`) ② code+params → ko·en 결과(키 param 6종 각 1건 + `{x}` 한 번 채움 + 없는 키 대체) ③ 파일명 토큰 `{p}`. Rust(error_tests·presets 시험 1곳)와 TS(messages.test·useGeneralAttrs.test·FormFields 시험)가 같은 파일을 읽어 단언 | shared/fixtures/i18n/rules.json(새) · error_tests.rs · ui/messages.test.ts · shell/useGeneralAttrs.test.ts · (+`{p}` 두 시험은 파일 수가 넘으면 S7b 로) | high | 나중 — 트리거: KEY_PARAMS·언어 판정·`{p}` 중 하나를 바꾸는 발주 전 |
| S8 | s5x-dup-small | 같은 규칙 세 곳을 한 원천으로(D5 `templateLabel` 도우미·D6 UNKNOWN_DETAIL 한 상수·D7 connName 사용). 화면·오류 출력 불변 | features/generate/TemplateGallery.tsx · VariantCard.tsx · ai/http/classify.rs · ai/run_error.rs · settings/usage/UsageSettings.tsx | medium | 나중 — 5.6 사이 빈 슬롯 |

대안 비교 [제안]:
- S5 대안: 인코더를 기존 `assets/image.rs`(117줄, Images importer)에 합침 → 새 파일이 없다. 그러나 image.rs 는 "업로드 검증" 축이고 인코더는 "붙여넣기 출력 품질" 축이다. 바뀌는 이유가 달라 새 파일을 권한다.
- S1·S6 대안: 인라인 시험을 그대로 두고 Q1 해석(운영 줄만 봄)으로 둔다 → 발주 0. 그러나 presets/store.rs 는 전체 500 이라 한 줄만 더해도 folder-check 500 초과가 된다. 이 파일만은 해석과 상관없이 나눠야 한다.
- S7 대안: KEY_PARAMS 목록 자체를 `shared/*.json` 으로 옮겨 두 쪽이 읽음 → 목록은 모이지만, 채움 규칙(D2 의 매칭 차이)·from_tag 는 못 잡는다. 고정값 시험이 더 넓게 막는다.

## 6. 5.6(스킬) 착수 전 — 꼭 / 나중
### 꼭
| # | 파일 | 문제 | 권고 발주 |
|---|---|---|---|
| K1 | docs/design/baseline.md · docs/structure.md | F14 가 반영되지 않음(error 두 카탈로그·Lang, ui 언어 상태, `messages.en.json`, D6 params 키 규칙). D3 표에 이미 있는 운영 간선 2개(assets→platform·jobs→logging)가 없음 [실측]. 5.6 구조안은 새 `skills` 모듈 간선을 D3 표로 판정한다. 표가 낡으면 이미 있는 간선을 "새 가로 의존"으로 오판하거나 언어 인자 규칙을 다시 만든다 | documenter 1건(2파일, 완료 기준 "§4 표의 두 문서 행이 코드와 같음") |
| K2 | app/CLAUDE.md 외 4개 안내 | "문구 추가는 ko 파일만"·"화면 문구는 한국어" [실측]. 5.6 새 키 발주가 en 을 빠뜨리면 T14.1 에서 실패하고 재발주한다 | 메인 직접(S2) |
| K3 | jobs/generate.rs `prepare` 69줄 | 함수 상한 초과(기존). 로드맵 5.6(사용자 확정 2026-12-10)이 "스스로 쓰기 = 요청에 본문을 넣음, 쓰는 곳 시안 생성·대화 수정"이라 PromptInput 조립이 있는 이 함수가 더 커진다 | S3(1파일) |
| K4 | presets/store.rs 500 · platform/other.rs 350 | 시험 포함 상한 도달 / 안내 파일이 "더하면 나눔" — 버그 수정 한 줄도 위반 | S1(4파일, medium) |

### 나중 (트리거)
- S4·S5 assets — V2 새 입력 종류·클립보드 실기 수정 전. **5.6 의 스킬 추가(폴더·zip·글 붙여넣기)를 assets 에 넣지 않는다**: mod.rs 343 운영 줄이라 넘친다. 데이터 소유(D5 `skills/`)도 다르다 → 5.6 구조안에서 새 모듈로 [제안]
- S6 conform·fonts — 그 파일 다음 수정 전 · S7 공유 고정값 — 언어 규칙을 바꾸는 발주 전 · S8 작은 중복 — 빈 슬롯
- `error::text`(ko 고정 조회, 지금 `ai/conn.rs:119 short_name` 한 곳만) — 5.6 새 오류 params 발주 Note 에 "params 에 `error::text` 결과를 싣지 말고 키를 싣는다(T14.5)" 한 줄. 이 패턴은 5.5b 가 clipboard.rs:334·jobs/select.rs:30 에서 지운 바로 그것이다. 발주 0
- 5.6 구조안에서 정할 것(지금 결정하지 않음): 공개 깃허브 링크 내려받기의 HTTPS 경로 — D3 는 reqwest 를 `ai/http` 에만 둔다. 선택지: skills → ai/http client(새 간선) / 자체 클라이언트(D3 예외). zip 크레이트 라이선스. 기본 스킬 본문을 Rust 리터럴로 두면 T14.9 가 막으므로 `resources/` 파일로 둔다. 기본 스킬 본문의 언어(ko 한 벌·두 벌)는 [모름 — 5.6 F 인터뷰]

## 7. 손대지 않아도 되는 것
- D3 모듈 경계·ai 하위 폴더 배치·features 의존 방향 — 5.5b 새 간선 0 [실측]
- 언어 값 목록 일반화(D8) — 두 언어 확정, V 항목 아님
- 언어 인자 파싱이 명령 함수가 아니라 store·create·clipboard 안에 있는 것 — 네 곳 모두 부작용 전 첫 줄이다 [실측 presets 안내 "잠금·읽기 전"]. 옮기면 이득 없이 시그니처만 바뀜
- `ProviderRef.name`·`AppError.message`(ko, 진단용)·AI 지시문 한국어 한 벌 — s55b 결정 그대로
- 운영 ≤300·전체 <480 인 인라인 시험 파일(validate·svg_clean·svg_limits·storage/assets·logos·validate_design·history·refit·smoke) — Q1 해석 안에서 위반 아님
- 시험 파일 480~494 3개 — 미리 나누지 말고 새 시험은 새 파일로(Note)
- `lib.rs` `commands`(목록 매크로)·`setup` 55 — 기존, 시작 순서가 바뀔 때만
- 중첩 모듈 안내 파일 계층(folder-check 27건) — 설계대로(Q2 는 표시 처리만)
- usage view `spanText` 구조·connText 동적 키 — T14.1 키 집합으로 잡힘

## 8. 질문 (메인 → 필요하면 사용자)
| # | 질문 | 권장 | 선택지 | 누가 |
|---|---|---|---|---|
| Q1 | 인라인 시험이 든 Rust 파일의 줄 수 기준 | 운영 줄(첫 인라인 `mod tests {` 앞) ≤350 + 파일 전체 ≤500 — 지금 쓰는 해석, folder-check 와 같음. 위반은 presets/store.rs 경계 1개 | 이 안 / 파일 전체 ≤350(11파일 위반 → 시험 분리 약 6발주) / 인라인 시험 금지(모두 `_tests.rs`) | 메인(코딩 규칙 해석이라 루트 안내 한 줄로 적으면 사용자 확인) |
| Q2 | folder-check "구조 위반 27"(하위 CLAUDE.md) | 설계된 계층이라 부채 등록(종류 구조, 사유 "모듈 안내 계층 — structure.md")으로 표시만 끔 | 등록 / 그대로 둠(매번 27건 소음) / 계층을 줄임(비용 큼, 이득 없음) | 메인 |
| Q3 | S1·S3 를 5.6 전에 따로 할지 | S1 따로(medium·기계적), S3 는 5.6 분할안 첫 발주로 묶음 | 둘 다 따로 / 둘 다 5.6 에 묶음 / S1 만 | 메인 |

## 9. 확인 못 한 것
- 빌드·시험을 돌리지 않았다. 시험 수 1091·1519 는 세션 메모 값이다 [모름 — 실측 아님]
- 함수 길이는 괄호 세기 스크립트로 쟀다. 문자열·매크로 안 괄호로 생길 수 있는 오차는 [추정 ±2]이다. TS 는 `function`·`const x = (…) => {` 형태만 셌다. 다른 꼴(객체 메서드·중첩 화살표)은 [모름]
- clipboard_tests.rs 에 인코더 단독 시험이 있는지(S5 파일 수) [모름]
- `docs/.nojekyll`·`docs/third-party-notices.md` 를 docs 루트에 둔 이유 [모름]
- TS 운영 파일 중 CSS 줄 수 — 250 이상 0 [실측], 함수 50 초과 TS 는 위 2개 외 [모름 — 스크립트 범위 밖 꼴]
