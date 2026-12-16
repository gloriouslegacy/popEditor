# 단계 6 끝 구조 점검 — 출력 (F9) (초안, architect 2026-12-16)

> 범위: 커밋 `8dcb089^..e53a89e`(23건) [실측 git log] · 근거: `s6-structure.md`(§2~§10) · `docs/structure.md` · baseline D3·D5 · render.md R4 · 모듈 안내(src-tauri·core·render·fonts·projects·settings·assets·ipc·features·editor·shell·canvas) · 코드 실측(wc, `#[cfg(test)]` 위치, `crate::` 간선 grep, TS import grep, 중복 grep)
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드·안내 파일은 고치지 않았다. 시험은 돌리지 않았다(§7).
> 안내 파일이 없는 폴더 [실측]: `src-tauri/src/export`·`src-tauri/src/storage`·`src-tauri/src/platform`·`src/features/export`. storage·platform 은 루트 안내(src-tauri/CLAUDE.md)가 대신한다.

## 0. 결론 (메인이 읽을 칸)
- **판정: 단계 7 진입 가능. `높음` 은 없다.** 화면 쪽 feature 끼리 간선은 0이다. 백엔드 가로 간선은 구조안 §2-2 대로이고, 구조안 밖 간선 둘(export → assets `TmpAssets::get`, export → boot `DataDir`)은 baseline D3 표에 예외로 적혀 있다 [실측 baseline.md:58].
- **가장 비싼 문제: 문서와 구현이 어긋난 곳이 넷이다**(§1-5). ① D3 export 행에 projects·settings·storage 간선이 없고, D3 규칙("새 가로 의존은 이 문서에 절을 더한 뒤")이 요구하는 단계 6 절도 없다. ② D5 는 "export 는 tmp 에 넣기만"인데 print.rs 는 앞 인쇄 그림을 지운다. ③ render.md R4 측정 줄(`[j=] export: fmt= px= tiles= fonts= outlined= ms=`)이 구현되지 않았다. 지금 남는 것은 명령 종단 한 줄 `formats= files= failed= bytes= ms=` 이고 `job_scope` 도 쓰지 않는다. ④ structure.md export·render 줄이 낡았다. 문서 정정 발주(documenter) 1건으로 끝난다.
- **줄 수**: 운영 줄이 350 에 닿은 파일이 셋이다. render `raster.rs` 349, `pdf.rs` 344, export `run.rs` 340(운영 줄 기준) [실측]. 단계 7 Windows 실측에서 출력 버그가 나오면 이 셋부터 고치게 되므로 **"고치는 발주 앞에 선분할"** 조건을 건다(§1-3). 지금 미리 나눌 필요는 없다.
- **중복 7건은 모두 `낮음`~`중간`이고 부채로 남긴다.** 다만 PDF 최소 DPI 식(4곳)과 형식 → 확장자·벡터 판정(2벌·5곳)은 그 식이나 형식을 건드릴 때 먼저 합친다(§1-4).
- **단계 7 확인 목록에 넣을 것**: 인쇄 실제 크기 배율 `PRINT_MM_SCALE`(Linux 실측값을 모든 OS 에 씀) · Windows 경로 한도(260 UTF-16) 실제 확인 · 폴더 열기(ShellExecuteW). 이것은 구조 문제가 아니라 실측 공백이다(§5).

## 1. 구조 점검 표
### 1-1. 의존 방향 [실측 — export/*.rs `use crate::` 와 TS import grep]
| # | 간선 | 계획(s6 §2-2) | 코드 | 심각도 | 제안 · 시점 |
|---|---|---|---|---|---|
| D1 | features 끼리(export → 다른 feature) | 없음 | 0건. export 는 canvas·ipc·ui·domain 만 쓴다 | — | 맞음 |
| D2 | export → projects | `read::open_for_export`·`read::asset` | 그대로(inputs.rs·mod.rs) | — | 맞음. 단 `open_for_export` 는 canvas 불일치 때 design.json 을 다시 쓴다(read.rs:2 에 적힘). 받아들인다 |
| D3 | export → settings | `export_prefs` 만 | `SettingsStore::get_last_dir`·`set_last_dir` 만(folder.rs) | — | 맞음 |
| D4 | export → fonts·storage·platform·render·core | 구조안대로 | 그대로 | — | 맞음 |
| D5 | **export → assets** | 없음(storage `put_asset` 만) | mod.rs:20·165 `TmpAssets::get` — 인쇄 그림 지우기 전 첨부 키 확인 | 중간 | D3 표 예외로 적혀 있다. 시나리오: tmp 비우기 규칙이나 첨부 메타 구조를 바꾸면 assets·export 두 모듈을 고쳐야 하고, "tmp 소유는 assets"(D5)가 깨진다. [제안] `TmpAssets` 에 `remove_unless_attached(key)`(또는 `replace_scratch(old, new)`)를 두고 export 는 그것만 부른다. 그러면 D6 간선도 사라진다(assets 가 data_dir 을 가짐). 4파일(assets/mod.rs·export/mod.rs·print.rs·print_tests.rs) 1발주 · **부채**(다음 export 수정 때) |
| D6 | **export → boot `crate::DataDir`** | 없음 | mod.rs:164 — 기능 모듈 가운데 boot 상태를 직접 읽는 곳은 export 하나뿐 | 중간 | 안쪽(기능 모듈)이 바깥(boot)을 아는 역행이다. D3 표에 예외로 적혀 있다. 시나리오: 스모크·시험용 데이터 폴더 바꿔 끼우기를 상태마다 따로 하게 되면 export 만 따로 고쳐야 하고, 시험도 boot 상태를 흉내 내야 한다. D5 의 [제안]으로 함께 없어진다 · **부채** |
| D7 | export → logging `job_scope` | 쓰기로 함(§3 측정) | 0건 | 중간 | §1-5 ③ 과 같은 건(R4). Q1 |
| D8 | storage·platform → export | 없어야 함 | 0건 | — | 맞음 |

### 1-2. 공개 진입점 [실측 handlers.rs:12~16·ipc/index.ts:21~22·features/export/index.ts]
| 쪽 | 진입점 | 판정 |
|---|---|---|
| 백엔드 명령 | `export_prepare`·`export_pick_folder`·`export_open_folder`·`export_run`·`export_print_image`(5개, `export_print_open` 은 P0a 결과로 만들지 않음) | 구조안 §3 과 같다. 반환 모양만 바뀌었다: run = `{files, failures[{format, error}], designWarnings, warnings}`(구조안은 `{files, error, notices}`), prepare 에 `name·w·h·formats·dpi·jpgQuality` 가 더해졌다. 화면 ipc 타입과 일치 [실측 ipc/export.ts] |
| 새 crate 공개 항목 | platform `open_folder`·`is_local_absolute`·`LOCAL_DIR_EXAMPLE`·`PathLimit`·`check_output_path` · storage `write_new` · projects `read` 모듈 · fonts `layout_bundle`·`LayoutBundle`·`UsedFont` · settings `get_last_dir`·`set_last_dir` · core `export_names`·`ExportFile` · render `scene`·`raster`·`encode`·`pdf`·`image_src` 모듈 + `PathSeg` | 각 모듈 안내에 없다 → §3 초안에 넣었다 |
| ipc | 묶음 이름 `exporter`(파일 `export.ts`) — `export` 가 예약어라 "묶음 이름 = 백엔드 모듈" 규칙의 예외 | ipc 안내에 예외로 적는다(§3-8) |
| 화면 | `ExportScreen` 만 | 맞음 |

### 1-3. 줄 수 예산 [실측 wc · 운영 줄 = 첫 인라인 `#[cfg(test)] mod` 앞]
| 파일 | 운영/전체 | 한도 | 심각도 | 제안 · 시점 |
|---|---|---|---|---|
| render/src/raster.rs | 349/349 | 350 | 중간 | **고치는 발주 앞에 선분할**: `Inputs::image`·`reduced`·`premultiply`(262~332행, 약 70줄)를 `raster_image.rs` 로 옮긴다. 기준: "이미지 맞춤·축소 규칙이 바뀔 때" |
| render/src/pdf.rs | 344/344 | 350 | 중간 | 같은 조건: `image`·`pic`·`whole`(211~322행 일부, 약 60줄)을 `pdf_image.rs` 로 옮긴다 |
| export/run.rs | 340/342 | 350 | 중간 | 같은 조건: 이름 묶음·오류(`bundle_names`·`name_error`·`save_error`, 170~226행 약 55줄)를 `names.rs` 로 옮긴다. 기준: "파일 이름·충돌·경로 한도 정책이 바뀔 때". §1-4 #3 을 하면 `check_page` 가 줄어 8줄 남짓 여유가 생긴다 |
| render/src/layout.rs | 343/343 | 350 | 낮음 | 단계 6 에서 바뀌지 않았다. 줄바꿈 규칙은 ADR 먼저라 자주 바뀌지 않는다. 고칠 때 `layout_runs.rs` 분리 |
| render/src/svg_clean.rs | 244/467 | 운영 350·전체 500 | 낮음 | 규칙 안. 다음 수정 때 `svg_clean_tests.rs` 로 |
| core/src/limits.rs | 231/359 | 운영 350·전체 500 | 낮음 | 규칙 안. 키 하나에 시험 포함 3~4줄씩 는다. 전체 450 넘기 전에 `limits_tests.rs` 로 |
| error.rs | 307/310 | 350 | 낮음 | 코드 한 개에 1줄. 단계 7 은 코드가 늘 일이 적다 [추정] |
| features/export/Export.module.css | 286 | CSS 300 | 낮음 | 다음에 더할 때 인쇄 모양을 `Print.module.css` 로 |
| features/export/useExport.ts `useExport` | 함수 약 48줄 | 50 | 낮음 | 다음에 더할 때 `planOf` 처럼 반환 조립을 뗀다 |
| 시험 파일 | run_tests 409 · render tests/pdf 426·raster 415·scene 410 · editor/undo.test 369 | 500 | 낮음 | 더할 때 주제별로 새 파일(`pdf_place.rs` 같은 꼴) |
- 커진 추세: 단계 6 에서 render src 가 9파일에서 18파일로 늘었고 약 +2,000줄이다 [실측 wc]. 단계 7 은 릴리스·Windows 실측이라 기능이 늘지 않는다. 그래서 위 선분할은 **조건부**(그 파일을 고치는 발주가 생길 때만)로 둔다.

### 1-4. 중복 [실측 grep — 줄 번호는 현재 HEAD]
| # | 중복 | 곳 | 비싸지는 변경(시나리오) | 심각도 | 제안 · 시점 |
|---|---|---|---|---|---|
| 1 | `TempDir` 시험 도우미 | Rust 32파일(단계 6 에서 +5: export mod.rs·run_tests·inputs_tests·folder_tests, settings/export_prefs_tests). storage/mod.rs:94 에 `pub(super)` 판이 이미 있다 | 임시 폴더 정리 방식(예: 실패 때 남기기)을 바꾸면 32곳 | 낮음 | 부채. [제안] `#[cfg(test)] pub(crate) mod testkit`(crate 하나)에 두고 **새 시험만** 쓴다. 옛것은 옮기지 않는다 |
| 2 | `blocking` 명령 경계 도우미(spawn_blocking + JoinError → E_IPC + 종단 한 줄) | assets/mod.rs:230 · export/mod.rs:194 · projects/commands.rs:67 · skills/mod.rs:48 · settings/commands.rs:86(+`join_error`) · 인라인 fonts/layout.rs:34·jobs/lifecycle.rs:165 — 7곳 | D6-1 종단 줄 꼴을 바꾸면(예: 모든 명령에 `[j=]`) 7모듈 | 낮음 | 부채. 모듈마다 로그 target·성공 줄이 달라 통째로는 합치지 않는다. 고칠 일이 생기면 JoinError → E_IPC 변환만 `error` 옆 공용 함수 하나로 |
| 3 | PDF 페이지 상한 → 최소 DPI 식 | core validate.rs:207(`preset_warnings`) · export run.rs:157(`check_page`) · render pdf.rs:136(판정만) · TS exportRules.ts:49(`pdfMinDpi`) — `MM_PER_INCH_X10` 상수 4벌 | 상한 의미를 바꾸면(예: 긴 변 → 두 변 각각, 반올림) 4모듈. 하나라도 빠지면 화면은 PDF 를 켰는데 백엔드가 E_RANGE 로 거부한다 | 중간 | **식을 바꿀 때 먼저 합친다**(부채). [제안] core `pub fn pdf_min_dpi(w, h, dpi) -> Option<u32>` 하나를 두고 validate·export·render(render → core 의존 있음)가 부른다. TS 는 같은 식을 두되 `shared/fixtures/pdf-page/` 사례로 양쪽 시험. 3~5파일 1발주 |
| 4 | 형식 → 확장자 · 벡터 판정 | 확장자: core export_names.rs:19 · presets/mod.rs:289(`ext`). 벡터(PDF·.ai) 판정: run.rs:91 · exporter.rs:93·123 · core validate.rs:209 · TS exportRules.ts:56. 형식 라벨 표: TS exportRules.ts `FORMATS` · presets/presetDraft.ts:207 | 형식 하나 추가(V1) 또는 `.ai` 이름 규칙 변경 → 프리셋 화면의 파일 이름 미리보기와 실제 출력 이름이 어긋날 수 있다 | 낮음 | 부채(새 형식을 정할 때 먼저). [제안] core `OutputFormat::ext()`·`is_vector()` 두 메서드. Rust 쪽 match 는 컴파일러가 빠진 곳을 잡으므로 위험은 TS 2곳에 남는다 |
| 5 | 대체 폰트 판정 `Object.values(layouts).some(l => l?.fallback)` | features/export/ExportScreen.tsx:59 · generate/VariantCard.tsx:39 (+ 백엔드 export/inputs.rs:73 출력 뒤 경고) | "일부 글자만 대체면 경고 안 함"처럼 뜻을 바꾸면 3곳. 출력 전 확인창과 출력 뒤 경고가 서로 다르게 말한다 | 낮음 | 부채. [제안] canvas 에 `hasFallback(layouts)` 한 줄(두 TS 곳). 대안: `export_prepare` 가 `layout_bundle` 로 fallback 을 돌려줌 — 판정이 백엔드 하나로 모이고 내보내기 버튼이 미리보기 레이아웃을 기다리지 않는다. 대신 prepare 가 레이아웃 시간만큼 늦어지고 반환 모양이 바뀐다 |
| 6 | `formatBytes`(KB·MB 표기) | features/export/FileList.tsx:13 · generate/Attachments.tsx:23(같은 식) | 표기 규칙(GB·소수 자리)을 바꾸면 2곳 | 낮음 | 부채. ui 를 다음에 고칠 때 `ui/format.ts` 로 |
| 7 | 미리보기 열기(projects.open → useFontDeps → useLayouts → DesignView) + `fontSource` | features/export/ExportScreen.tsx:19~79 · projects/ProjectThumb.tsx:7~70 (fontSource 는 generate·editor 에도) | 열기 실패 처리나 폰트 목록 로그를 바꾸면 2~4곳 | 낮음 | **남김**. 두 곳이 실제로 다르다(썸네일은 앱 전체 차례 줄, 출력은 대체 폰트 콜백). 합치려면 export → projects feature 간선이 생기거나 canvas 가 ipc 를 알아야 한다(금지). 세 번째 사본이 생기면 다시 본다 |

### 1-5. ADR·안내 파일과 코드 불일치 [실측]
| # | 문서 | 코드 | 심각도 | 처리 |
|---|---|---|---|---|
| ① | baseline D3 export 행: fonts·domain·platform·render·assets·DataDir | + projects(read)·settings(last_dir)·storage(write_new·put_asset·tmp)·error·tauri-plugin-dialog. D3 본문에 "(단계 6) 새 가로 의존" 절도 없다(s6 §2-2 가 제안한 문장 미반영) | 중간 | **단계 7 전** documenter: D3 행 교체 + 단계 6 절 한 단락(s6-structure §2-2 문장 + assets·DataDir 예외 사유) |
| ② | baseline D5:81 "export 는 넣기만, 비우기는 기존 시점" | print.rs:66~69 가 앞 인쇄 그림 하나를 지운다(첨부와 같은 키는 남김) | 중간 | **단계 7 전** 문서를 코드에 맞춘다("앞 인쇄 그림 하나만 지움, 첨부 키 확인은 assets 에 물음"). 구조 정리는 §1-1 D5 [제안](부채) |
| ③ | render.md R4:47 측정 줄 `[j=<작업ID>] export: fmt= px= tiles= fonts= outlined= ms=` · s6 §3 "job_scope 로 감싸고 형식마다 한 줄" | 명령 종단 한 줄 `run result=ok formats=n files= failed= bytes= ms=` + 부분 실패 한 줄. `job_scope`·px·tiles·fonts·outlined 없음 | 중간 | Q1. 단계 7 은 큰 출력의 시간·메모리를 사용자 PC 에서 처음 보는 단계라, 로그로 무엇을 볼지 지금 정해야 한다 |
| ④ | structure.md:47 export "의존: fonts, domain, platform, render" · :34 render "(단계 2 뼈대, 초안)" | §1-1 표대로 | 낮음 | 단계 7 전 documenter(①과 같은 발주). 바꿀 줄은 §3-11 |
| ⑤ | render 안내 "tiny-skia·krilla 는 dev 전용", 표에 scene·raster·pdf 가 "(단계 4~6)" | 본 의존 + 파일 9개 생김 | 낮음 | §3-4 초안 |
| ⑥ | editor 안내 "주 버튼 '출력'은 F9" | 버튼이 생김(saveNow 뒤 이동) | 낮음 | §3-10 초안 |
| ⑦ | settings 안내 "이후 F9 마지막 출력 폴더" | `export.lastDir` 있음(export_prefs.rs) | 낮음 | §3-7 초안 |

### 1-6. 변경 축 V1(출력 형식 하나 추가) 수정 파일 수 [실측 grep, 추정 포함]
- 지금: core preset.rs(enum — **저장 형식이라 되돌리기 어려움**, gen 재생성) · core export_names.rs · presets/mod.rs(`ext`) · export/exporter.rs(`Drawers::get`·`files`) · export/run.rs(`vector`) · features/export/exportRules.ts · features/presets/presetDraft.ts · messages.ko/en(`L_OUT_*`·`I_EXPORT_FMT_*`) — **6모듈 9파일 이상**. baseline 의 목표는 "export/<형식>.rs + 출력 화면 선택지(2모듈)"이다.
- §1-4 #4 를 하면 6모듈 7파일이 된다. 남는 것(저장 enum·두 화면의 선택지·문구)은 형식이 저장 데이터에 들어 있는 한 피할 수 없다. [제안] 구조를 바꾸지 말고 baseline 목표 문장을 현실(enum + Exporter 구현 + 두 화면 선택지 + 문구)로 고친다. 새 형식 요구가 없으므로 추상화는 더하지 않는다.

## 2. 단계 7 전 처리 묶음 [제안]
| # | 역할 | 내용 · 완료 기준 | 파일 |
|---|---|---|---|
| R1 | documenter | §1-5 ①②④ + §1-6 목표 문장 + Q1 답에 따라 R4 줄 · 완료: D3 행·단계 6 절·D5 줄·structure.md 두 줄·render.md R4 가 코드와 일치 | baseline.md · structure.md · render.md |
| R2 | 메인 | §3 초안 승인 뒤 안내 파일 옮기기(새 2: src-tauri/src/export·src/features/export, 고침 8) | 안내 파일 |
| (조건부) | implementer(medium) | raster.rs·pdf.rs·run.rs 선분할 — **그 파일을 고치는 발주가 생길 때 그 앞에** · 완료: 순수 이동, 시험 수 같음 | 파일마다 2 |
- 나머지(§1-1 D5·D6, §1-4 전부)는 부채로 남긴다. 트리거는 각 칸에 적었다.

## 3. 안내 파일 새 전문 초안 (각 30줄 이하 · 기존 꼴)
### 3-1. `app/src-tauri/CLAUDE.md`
```markdown
# app/src-tauri — Rust 백엔드 (Cargo 워크스페이스)
역할: 모든 외부 I/O(데이터 폴더·업데이트·OS·AI CLI·AI HTTPS·렌더·출력 파일). 앱 크레이트 모듈: boot(lib.rs·handlers.rs)·error·redact·logging·platform·storage·assets·update·smoke·fonts·presets·settings·ai·templates·projects·jobs·skills(단계 5.6)·export(단계 6).
워크스페이스 멤버: `crates/core`(popeditor-core, 저장 형식·도메인 규칙·수치 한계·출력 파일 이름) · `crates/render`(popeditor-render, 폰트 정보·SVG 정리·레이아웃·그리기(scene·raster·encode·pdf)·이미지 축소)
설계: docs/design/baseline.md D3~D6·D6-1(실패 로그) · docs/design/release.md R2~R8 · docs/design/design-format.md(F7 포함) · docs/design/render.md · docs/design/ai-cli.md · docs/design/connect.md(단계 5.5) · docs/nav-drafts/linux-release.md(Linux) · docs/nav-drafts/s4-structure.md · s5-structure.md · s5-review.md · s55-structure.md · s55-chatgpt-removal.md · s55b-structure.md(F14) · s55b-review.md · s56-structure.md(F15) · s56-review.md(field 키화) · s6-structure.md·s6-precheck.md(F9 출력) · s6-review.md(6 끝 점검)

공개 진입점
- 명령: `update_check`·`update_install` · `smoke_ready` · `fonts_list`·`fonts_upload`·`fonts_delete`·`fonts_layout` · `presets_list`·`presets_get`·`presets_save`·`presets_duplicate`·`presets_delete`·`presets_validate`·`presets_add_logo` · `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_enabled`·`settings_save_key`·`settings_delete_key`·`settings_unlock_keys`·`settings_set_model`·`settings_refresh_models`·`settings_set_general`·`settings_login`·`settings_login_cancel`·`settings_login_code`·`settings_logout`·`settings_open_link`·`settings_usage`·`settings_set_usage` · `templates_list`·`templates_save`·`templates_delete` · `assets_import`·`assets_paste`·`assets_clear_tmp` · `jobs_generate`·`jobs_edit`(작업 ID, Channel 이벤트)·`jobs_cancel` · `projects_create`·`projects_save_design`·`projects_rename`·`projects_reapply`·`projects_list`·`projects_open`·`projects_delete`·`projects_history`·`projects_record_edit`·`projects_undo` · `skills_list`·`skills_get`·`skills_save`·`skills_delete`·`skills_set_enabled`·`skills_import_folder`·`skills_import_zip`·`skills_import_text`·`skills_import_link`·`skills_export` · `export_prepare`·`export_pick_folder`·`export_open_folder`·`export_run`·`export_print_image` (이름 `<모듈>_<동사>`, 반환 `Result<T, AppError>`) · `app_version`(boot 소속, 등록은 `crate::app_version` 경로). 등록은 handlers.rs `commands()`(`generate_handler!` 명령 목록 데이터라 함수 50줄 상한 예외 — 메인 결정 2026-12-16)
- `main` 첫 줄: 인자가 정확히 `--popeditor-pdf-draw` 하나면 숨은 PDF 그리기 모드(assets `pdf_child_main`)로 끝나고, single-instance·Tauri 는 그 뒤
- URI 스킴 `popasset://<영역>/<키>`(boot 등록, builtin-fonts → fonts, 그 밖 → storage::resolve). Windows 는 `http://popasset.localhost/<영역>/<키>`. 형식 밖 404·본문 없음. 인쇄 그림도 `tmp` 영역
- boot `setup()`: log → `core::limits::check_all()`(실패면 ERROR 한 줄 후 Err) → updater → 데이터 폴더(`DataDir` manage) → `manage_stores`(상태 FontStore·PresetStore·SettingsStore(먼저 `models-cache.json` 을 ai 등록부로)·SkillStore·StatusCache·UsageCache·TemplateStore·TmpAssets·JobStore·ProjectStore manage → tmp 비우기·참조 없는 로고 정리·프로젝트 `.new-*`·`.del-*` 정리 1회) → 백그라운드(`ai::keys::start_once` → 첫 상태 확인) → 끝에서 메인 창 생성(`create:false`, 저장된 테마 `settings::window_theme`). `RunEvent::Exit` 에서 사용량 조회 취소(`cancel_all`, 띄운 프로세스 0개)·tmp 비우기
- error: 두 문구 파일(`shared/messages.{ko,en}.json`) include · `Lang{Ko,En}`·`from_tag`·`from_arg`(ko·en 밖 → E_FORMAT field `language`)·`text_in(lang, &str)`·`message_in(lang)`·`message()`(ko, 로그용) · `for_log()`·`for_log_code()`(params 없이 코드·원인만 — 출력 경로가 든 params 를 로그에서 뺄 때). `error_codes!` 는 줄마다 속성 — 만드는 곳 없는 코드는 `#[cfg_attr(not(test), expect(dead_code, reason))]`. 저장 기본 글을 만드는 명령(presets_duplicate·templates_save·projects_create·assets_paste·skills_export)은 `language` 인자
- `tauri.conf.json`(식별자 `io.github.gloriouslegacy.popeditor`, NSIS currentUser, updater, CSP: self·popasset·ipc만, `unsafe-*` 금지) · `Cargo.toml`(버전 원천, rust-version 1.92) · `resources/fonts/`(내장 폰트 6종 + OFL) · `resources/templates/builtin.json` · `resources/skills/`(기본 스킬 4종) · `tests/fixtures/`(실측 벤치 입력·`prompt/` 지시문 바이트 고정 T15.6)

의존
- 크레이트: 앱 → render → core. core·render 는 tauri·파일·시계 I/O 없음. 앱 직접 의존 추가분: sha2·getrandom·imagesize(헤더 크기만)·hayro·pdfium-render(동적 로드만)·reqwest·rustls(ring)·tokio(rt·time — ai/http 만)·base64(alloc 만)·platform 만 쓰는 windows-sys·libc(Unix), dbus-secret-service·gtk(Linux) · zip·flate2(`rust_backend`) — skills 만 · tauri-plugin-dialog `=2.8.4`(`default-features = false`, `xdg-portal`, 2026-12-16 사용자 확정, Linux 는 xdg-desktop-portal 필요, Rust `blocking_*` 만 — skills·export. 딸려 온 tauri-plugin-fs 2.7.1 은 lock 고정·등록 안 함)
- 안쪽 → 바깥 금지: error·redact 는 크레이트 안 모듈을 import 안 함, storage·update 는 smoke·fonts·presets 를 모름. smoke → error·storage. settings → (ai, storage), ai 는 storage·tauri·skills 모름. skills → storage·settings·ai(`skill_source`). jobs → ai·settings(읽기)·presets·templates·assets·logging·skills. assets → platform·redact. projects → storage·core 만. export → fonts·projects(`read` 만)·settings(`last_dir` 만)·storage·platform·render·assets(`TmpAssets::get` 만)·boot `DataDir`(D3 예외, s6-review §1-1) — 이들은 export 를 모름
- 다른 모듈은 `mod.rs` 의 `pub(crate)` 항목만(예외: assets `pdf_child_main` 은 `pub`, projects `read` 모듈). 기능 모듈끼리 가로 의존은 baseline D3 표에 있는 것만
- OS 분기는 `platform` 안 `#[cfg]` 로만(windows.rs·windows_cred.rs·other.rs(Unix 공통)·linux.rs·linux_cred.rs, 시험 mod_tests.rs·other_tests.rs). 출력: `open_folder`·`is_local_absolute`(Windows 는 드라이브 경로만)·`check_output_path`(Unix 바이트 255/4095, Windows UTF-16 255/259)
규칙
- 플러그인 등록 순서: single-instance 첫 번째 → dialog → (setup 안) log → updater. capabilities 에 updater·dialog·fs 권한을 넣지 않는다(대화상자는 Rust 쪽만)
- 데이터·로그 폴더 생성 실패: boot abort 한 줄(ERROR) → `platform::fatal_dialog`(E_DATA_DIR, OS 언어 `platform::os_language_tag` → `Lang::from_tag`) → 종료 코드 1(스모크 모드면 대화상자 없이 표식 후 2)
- core·render 오류를 E_ 코드로 바꾸는 곳은 앱 명령 경계. 오류 params 의 경로는 데이터 폴더 기준 상대 경로만, 데이터 폴더 밖(출력 폴더)은 파일 이름만. 수치 상한은 `popeditor_core::limits::get().<필드>` 하나로만. 오류 params 는 문구 키·id·숫자만(T14.5), 화면에 보일 수 있는 `field` 는 `L_FIELD_*` 키(2026-12-16 사용자 확정)
- 파일 쓰기는 storage 의 원자적 쓰기만: 데이터 폴더 `write_atomic`, 자산 `put_asset`(sha256 키), 데이터 폴더 밖 새 파일 `write_new`(덮어쓰지 않음). 데이터 폴더에 `meta.json {formatVersion:1}`
- 외부 입력: 바이트는 raw invoke 본문(경로 금지), JSON 은 개수·길이 사전 검사. 무거운 일·자격 증명 호출·대화상자·네트워크 받기는 `spawn_blocking`, 상태 락 밖에서. 믿을 수 없는 파서(PDF)는 자식 프로세스에서
- 로그 한 줄: `<RFC3339> <LEVEL> [s=<세션>] [j=<작업>] <target>: <msg>`, 포맷터에서 redact 후 줄바꿈 이스케이프. 사용자 문자열은 `{:?}`. 실패(D6-1): 번역 자리는 `.with_cause()`(사람 조치면 `.fault()`), 종단이 `e.level()`·`e.for_log()` 한 줄. 락 포이즌은 `into_inner`, join 패닉은 오류로 · 스모크 환경변수·표식 JSON 필드는 추가만
- 인라인 시험은 운영 줄 ≤350·파일 전체 ≤500 — 넘기 전에 `#[cfg(test)] #[path = "<x>_tests.rs"] <원래 가시성> mod tests;` 로. 동시에 도는 발주가 있으면 바꾼 파일만 rustfmt, 확인은 `--check`

테스트: `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` · 격리된 임시 키링·Xvfb 는 `dbus-run-session` 안에서 `cargo test -p popeditor --lib -- --ignored keyring`(또는 `xvfb-run -a … dialog`) · 실제 CLI 실측은 jobs 안내 파일
```

### 3-2. `app/src-tauri/src/export/CLAUDE.md` (새)
```markdown
# app/src-tauri/src/export — 출력 (F9)
역할: 출력 형식별 쓰기(Exporter, V1)·타일·파일 이름 묶음·출력 폴더·인쇄 그림 흐름이 바뀔 때 수정된다(그리기는 render, 이름 규칙은 core, 경로 한도는 platform)
설계: 명세 F9(T9.1~T9.10)·F11(PDF 폰트) · docs/nav-drafts/s6-structure.md §2~§7 · s6-precheck.md(P0a 인쇄·P0b 크레이트) · s6-review.md · docs/design/render.md R1·R4 · baseline D3·D4(V1)·D5·D6-1

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `export_prepare(projectId)` → `{name, w, h, formats, dpi, jpgQuality, folder{path, reverted}, warnings}`|null · `export_pick_folder` → folder|null(취소) · `export_open_folder`(경로 인자 없음, 못 열면 WARN 만·성공) · `export_run(projectId, formats, dpi, jpgQuality)` → `{files[{name, bytes}], failures[{format, error}], designWarnings, warnings[{code, params}]}`|null · `export_print_image(projectId)` → `{key, widthMm, heightMm}`|null(그림 `popasset://tmp/<key>`, 인쇄 창은 화면 `window.print()`). 없는·형식 밖 id = null

의존
- 들어오는 것: boot(handlers.rs 등록·lib.rs `mod export`)
- 나가는 것: fonts(`layout_bundle`·`UsedFont`)·projects(`read::open_for_export`·`read::asset` 만)·settings(`get_last_dir`·`set_last_dir` 만)·storage(`write_new`·`put_asset`·`tmp::tmp_assets_dir`)·platform(`open_folder`·`check_output_path`·`is_local_absolute`·`LOCAL_DIR_EXAMPLE`)·assets(`TmpAssets::get` — 인쇄 그림 지우기 전 첨부 키 확인만)·boot `DataDir`(인쇄 그림 tmp 위치, D3 예외)·render(scene·raster·encode·pdf·image_src)·core(`export_names`·`FileNameCtx`·`design_warnings`·limits)·tauri-plugin-dialog(folder.rs 만)·chrono(오늘 날짜)
- 금지: projects·settings·fonts·assets 가 export 를 아는 것(순환), 화면 인자로 받은 경로로 쓰기, 출력 폴더 쓰기를 `write_new` 밖에서, 새 줄바꿈·폰트 대체 규칙

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·DTO·`RUN_TURN`(export_run·인쇄 그림을 앱 전체에서 한 번에 하나, 뒤 호출은 블로킹 스레드에서 기다림)·`blocking`(spawn_blocking, 패닉 → E_IPC, 종단 한 줄 `<op> result=ok … ms=` / `result=rejected` + `e.level()`·`for_log_code()` — params 의 폴더·파일 이름은 안 실음) |
| folder.rs · folder_tests.rs | 지금 폴더: 설정 마지막 폴더(로컬 절대 경로·있는 폴더) → 아니면 문서/popEditor(문서 폴더 없으면 홈/popEditor)·`reverted`. 대화상자(메인 창 부모·지금 폴더에서 시작)로 고르면 로컬 절대 경로만 저장(밖이면 E_FORMAT field `L_FIELD_EXPORT_FOLDER`). 폴더는 만들지 않음(run 몫) |
| inputs.rs · inputs_tests.rs | `gather`: 열기(projects read) → `layout_bundle` → 경고(시안·대체 폰트 패밀리마다·SVG 글자) → scene → 이미지 고유 src 마다 디코드(헤더 픽셀 장당 `attachmentImageMaxPixels`·합계 `exportImagesMaxPixels` → E_IMAGE_PIXELS, 손상 E_FILE_BROKEN fault) |
| exporter.rs | `Exporter` 트레이트(V1) + Image(PNG·JPG 영역 흘려 쓰기)·Vector(PDF·.ai 같은 바이트). `Drawers` 가 Raster·PDF 를 종류마다 한 번만 준비. 타일은 PNG·JPG 만, 나머지 px 는 마지막 열·행. PDF 는 별도 스레드(패닉 → DrawError::Panic). 그리기 오류 → E_ 코드는 `app_error` 한 곳 |
| run.rs · run_tests.rs | 인자 검사(형식 1개 이상·중복 E_FORMAT, DPI·품질 E_RANGE `L_FIELD_DPI`·`L_FIELD_JPG_QUALITY`, PDF 페이지 상한 E_RANGE) → 묶음 이름(core `export_names`, 있음 확인은 폴더 직접, 한도 E_NAME_TOO_LONG·E_PATH_TOO_LONG) → 폴더 만들기 → 형식마다 `write_new`(이름 뺏김 = 이번에 쓴 것 지우고 다음 번호 묶음, 쓰기 실패 = 그 형식만 failures) → 경고(윤곽선은 PDF 를 썼을 때만). 운영 340줄 — 더하기 전에 이름 부분을 `names.rs` 로 |
| print.rs · print_tests.rs | 인쇄 그림: `RUN_TURN` 안에서 scene 을 긴 변 `printImageMaxPx` 이하로 그려 PNG(pHYs 도 같은 비율) → tmp put_asset → 바로 앞 인쇄 그림 하나만 지움(같은 키·첨부 키면 남김). mm = 캔버스 px ÷ 프리셋 DPI × 25.4 |

규칙
- 폴더는 대화상자·설정·기본 폴더로만 정한다(경로 인자 없음). 덮어쓰지 않는다(create_new 자리 잡기). 충돌 번호는 한 번 내보내기 묶음 전체가 같은 번호(시도 상한 9999 넘으면 E_SAVE)
- 로그·오류 params 에 출력 폴더 전체 경로 금지: E_SAVE `path` = 파일·폴더 이름만, 자산·폰트 손상만 데이터 폴더 기준 상대 경로. 로그의 id 는 앞 6자, 키는 앞 12자
- 줄바꿈·폰트 대체는 fonts `layout_bundle`(= `fonts_layout` 과 같은 검사·같은 함수, T9.8). 새 형식(V1) = `Exporter` 구현 + `Drawers::get`·`files` match + core enum·두 화면 선택지·문구(s6-review §1-6)
테스트: `cargo test -p popeditor export` — T9.1~T9.7·T9.9(run_tests 14: 4형식·타일·묶음 충돌·이름 길이·PDF 상한·부분 실패·윤곽선 경고·로그에 경로 없음)·T9.10 백엔드(print_tests 8)·폴더(folder_tests 9)·입력(inputs_tests 6)·타일 영역(exporter 2)·명령 경계(mod 3) · 실제 프린터·.ai 를 편집 프로그램에서 열기는 사용자 수동
```

### 3-3. `app/src-tauri/crates/core/CLAUDE.md`
```markdown
# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트·대화 기록 저장 형식, 검증 범위, 수치 한계, 파일명 규칙·출력 파일 이름 묶음, AI 와이어 정규화·수정 적용·변경 요약, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F7) · docs/design/baseline.md D3·D5 · docs/nav-drafts/s4-structure.md §1-1 · s5-structure.md · limits s4-review.md §13 · 스킬 상한 s56-structure.md §4-2 · 출력 이름 s6-structure.md §1·§7
공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·OutputFormat·Template·ProjectMeta·AssetInfo·FontRef·DesignWarning) · `limits::{get, check_all, Limits, LimitsError}` · `validate_*`·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings`·`design_warnings` · `normalize_*`·`copy_name(name, existing, suffix_one, suffix_nth)` · `refit` · `filename::{render, FileNameCtx}` · `export_names(set, rule, ctx, exists)`·`ExportFile{format, tile}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · AI 생성 `ai_wire` → `from_ai` → `apply_brand` → `conform` · `layout_differs` · 템플릿 `from_design`·`Placeholders`·`fit_to` · AI 수정 `edit_wire::{parse_ops, WireOps, EditWireError}` → `apply_ops::{apply_ops, OpsApplied}` · `diff::{summarize_diff, DesignChange…}` · `history`(ChatFile·ChatEntry·ChatResult·push_entry 등)

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·assets·fonts·boot·skills·export)·render 크레이트
- 나가는 것: serde·serde_json. ts-rs 는 dev 의존(`cfg_attr(test, derive(ts_rs::TS))`)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로 — 출력 날짜 `{date}` 도 호출자가). 예외: `cfg(test)` 의 `ts_gen` 생성물 쓰기. 화면용 문구·언어 판정

| 파일 | 역할 |
|---|---|
| limits.rs | `app/shared/limits.json` 을 `include_str!` 한 번·`OnceLock`. `check_all()` 빠진 키·틀린 타입·키 사이 관계 Err, `get()` 패닉 없음. 256KiB 는 jobs/prompt.rs 상한과 같은 값을 따로 가짐. 출력 키 `jpgQualityMin/Max/Default`·`printImageMaxPx`·`exportImagesMaxPixels`(단계 6). 전체 359줄 — 450 넘기 전에 `limits_tests.rs` 로 |
| design.rs · migrate.rs · asset_key.rs | Design·Element(kind 태그)·Shape(`Clone`) / `v` 확인·변환 체인·새 형식 거부 / 자산 키 형식 |
| preset.rs · template.rs · project.rs | 저장 파일 타입 + `impl Format`, 정규화. `OutputFormat{Png,Jpg,Pdf,Ai}` 는 프리셋에 저장되는 값(되돌리기 어려움). preset `copy_name`. template `from_design(id, name, design, &Placeholders)`·`fit_to` |
| validate.rs · filename.rs · export_names.rs | 프리셋 범위·안전 여백·PDF 페이지 상한 경고(최소 DPI — 같은 식이 export run.rs·render pdf.rs·화면 exportRules.ts 에도, 바꾸면 넷 다) / 파일명 토큰·금지 이름, 치환값의 금지·서식 문자 → `_`, Windows 예약 이름·끝 점/공백·맨 앞 점 정리, 120자 넘으면 `NameTooLong` / 한 번 내보내기 묶음 이름: 형식 확장자·타일 `_r<행>c<열>`·`{n}` 충돌 번호(묶음 전체 같은 번호, `{n}` 없으면 `_2` 꼬리, 9999 넘으면 `TooMany`), 있는지는 호출자 `exists`. 오류 enum ↔ E_ 코드 1:1 |
| validate_design.rs · warnings.rs | 시안 범위·canvas==preset / 경고 requiredMissing·safeMargin |
| ai_wire.rs · from_ai.rs · from_ai_tests.rs | 생성 응답(1MiB)에서 JSON 추출·와이어 타입 / 정책 표대로 Design 으로. 와이어 타입에 `Debug` 없음 |
| brand.rs · conform.rs · refit.rs | 브랜드 폰트·로고 / role 별 템플릿 자리 짝짓기 / 균일 맞춤·`scale_element`. conform.rs 는 386줄(시험 포함) — 시험을 `conform_tests.rs` 로 나눌 것 |
| edit_wire.rs · apply_ops.rs · apply_ops_tests.rs | 수정 응답 ops(`shared/ai/edit.schema.json`) / `apply_ops(design, &WireOps, preset, attachments, id_seed)` — 없는 요소·모르는 값은 건너뜀, AI 는 새 이미지 추가 불가 |
| diff.rs · history.rs | 요소 id 로 짝지은 변경 16종 / chat·undo 파일 타입·정규화·500줄 상한 |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6 규칙대로. 수치 한계는 `limits::get()` 에서만(limits.json 키를 더하면 `Limits` 필드도, 화면 쪽 `domain.test.ts` `RUST_LIMIT_KEYS` 도)
- 저장 쪽은 normalize → validate → 저장. 외부 JSON 경로(migrate·ai_wire·edit_wire)에 `unwrap`·`[]` 인덱싱 금지
- 화면에 나가는 타입에 `derive(TS)` 를 붙이면 `ts_gen`(lib.rs) 에 `sync::<T>()` 한 줄 추가
- `app/shared/fixtures/{design,template,project,safe-area,ai-wire,chat,undo,layout}/` 는 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 또는 `*_tests.rs` 로 분리
테스트: `cargo test -p popeditor-core`(출력 이름: filename·export_names 의 충돌·`{n}` 없는 규칙·타일·한글 단위·예약 이름 — T9.5·T9.7). `app/src/domain/gen/` 이 낡으면 갱신 후 실패, 갱신본 커밋 후 재실행
```

### 3-4. `app/src-tauri/crates/render/CLAUDE.md`
```markdown
# app/src-tauri/crates/render — 레이아웃·그리기 (popeditor-render)
역할: 줄바꿈·글꼴 대체·그릴 항목 목록(scene)·PNG/JPG 래스터·PDF 생성 방식, 출력 이미지 읽기, AI 첨부 사본 축소 규칙이 바뀔 때 수정된다
설계: docs/design/render.md(R1~R5) · docs/design/design-format.md · docs/design/connect.md V-8(image_fit) · docs/nav-drafts/s6-structure.md §2-3·§6·§7 · s6-precheck.md P0b(크레이트 판·라이선스·띠 메모리)
공개 진입점: `font_info(bytes)` · `svg_clean(bytes)` · `layout(&TextInput, &FontSet) -> Result<TextLayout, LayoutError>`(요소 하나, serde camelCase) · `image_fit(bytes, kind, max_edge, max_pixels)` · 출력(단계 6): `scene::build(&Design, &layouts) -> Scene` → `raster::Raster::new(scene, fonts, images, w, h, max)`·`region(Region)` → `encode::{png(raster, region, dpi, out), jpg(raster, region, dpi, quality, out)}`(`impl Write`) / `pdf::write(scene, fonts, images, size, dpi, max_mm) -> Pdf{bytes, outlined}` · `image_src::decode(bytes, kind, max_pixels, svg_fonts)` · `PathSeg`

의존
- 들어오는 것: app 크레이트 fonts(font_info·layout)·presets(svg_clean)·assets(svg_clean)·export(scene·raster·encode·pdf·image_src) · ai/http(image_fit)
- 나가는 것: popeditor-core·ttf-parser·roxmltree·rustybuzz·unicode-linebreak·unicode-segmentation·serde·png·zune-jpeg·jpeg-encoder(기본 기능 끔)·svgtypes·usvg/resvg 0.47(기본 기능 끔)·tiny-skia 0.12(BSD-3)·krilla 0.8.2(기본 기능 끔)·krilla-svg — 판은 `=` 고정, 올릴 때 라이선스·MSRV 1.92 확인(P0b 꼴) · dev: serde_json·pdf-extract
- 금지: tauri·std::fs·시스템 폰트 조회·시계 (src/ 한정, tests/ 는 골든·시간 측정에 사용 가능)

| 파일 | 역할 |
|---|---|
| font_info.rs | 패밀리·굵기·기울임·fsType(0x0002·0x0100·0x0200·해석 불가 → 윤곽선) 파싱 |
| svg_clean.rs · svg_css.rs · svg_limits.rs(+_tests) | 업로드 SVG 정리(허용 목록)·CSS 허용 목록·파서 방어(사전 스캔·use 증폭·data 이미지 상한). svg_clean.rs 전체 467줄 — 고칠 때 시험 분리 |
| layout.rs · layout_chars.rs | R2 줄 나눔(한글 → U+0800 AL 치환으로 keep-all, 긴 어절 grapheme, `\n`, 줄 끝 스페이스·탭 제외)·대체 런·half-leading / 문자 분류. 343줄 |
| image_fit.rs · exif.rs | AI 첨부 사본 축소(헤더로 픽셀 상한 먼저·박스 필터·같은 형식으로) / JPEG EXIF 방향·메타데이터 판정(목록 밖은 모두 메타데이터) |
| scene.rs · scene_types.rs · path_d.rs | 시안 + 레이아웃 → 그릴 항목(요소 행렬·fit 사각형·글리프 위치, 캔버스 px). 수식은 화면 canvas/svg.ts 와 같다 — 한쪽을 바꾸면 둘 다 / 타입 / path `d` → 절대 선분(svgtypes, 호 → 3차 곡선, 오류면 거부) |
| image_src.rs | 출력 이미지 원본: PNG·JPEG 헤더 픽셀 상한 → RGBA(EXIF 방향), SVG 는 다시 svg_clean → usvg(외부 href 막음·data 는 PNG·JPEG 만·글자는 넘겨받은 내장 폰트만) |
| glyph.rs | 글리프·도형 윤곽 → 경로(raster 와 PDF 윤곽선 대체가 함께 씀) |
| raster.rs · encode.rs | 그릴 항목 → tiny-skia, 맨 위부터 같은 가로 띠(256행)로 그리고 영역만 잘라 냄 / 영역 → PNG(sRGB·pHYs)·JPG, 띠씩 그려 바로 쓰고 버림. raster.rs 349줄 — 더하기 전에 이미지 준비를 `raster_image.rs` 로 |
| pdf.rs · pdf_text.rs | 페이지 = px × 72/DPI pt, 긴 변 > `max_mm` 이면 PageTooLarge, 도형 벡터·이미지 원본·SVG 벡터 / 포함 가능 폰트는 서브셋 + ToUnicode, 포함 금지는 glyph 윤곽(`outlined` 로 보고). pdf.rs 344줄 — 더하기 전에 이미지 준비를 `pdf_image.rs` 로 |

규칙
- 입력은 바이트·구조체만(파일 경로 금지), 출력은 `impl Write`. 내장 폰트 `app/src-tauri/resources/fonts/`(Pretendard v1.3.9·Noto Sans KR Sans2.004, OFL 동봉, 앱 크레이트가 `include_bytes!`)
- 폰트 대체 순서: 요소 폰트 → Pretendard(같은 거리면 가벼운 굵기) → Noto Sans KR → .notdef, OS 폰트 금지. 화면은 런의 실제 굵기를 그대로 써야 한다
- 정리된 SVG 는 화면에서 `<img>` 로만 표시(인라인 금지). 엔티티 선언 SVG 는 거부(사용자 확정). 애매한 입력은 거부 쪽
- 수치 상한은 이 크레이트에 두지 않는다 — 호출부가 `limits::get()` 값을 넘김(image_fit·image_src `max_pixels`, raster `max`, pdf `max_mm`)
- 오류(SvgError·FontError·LayoutError·FitError·SrcError·RasterError·EncodeError·PdfError)는 앱 명령 경계에서 E_ 코드로(FitError TooManyPixels → E_FILE_SIZE, 출력 쪽은 export `app_error`)
- 바이트를 훑는 코드는 `get`·`checked_add` 만, 패닉 경로 0. 줄바꿈 규칙(R2)을 바꾸면 저장된 시안 모양이 바뀐다 — ADR 새 절 먼저, 골든은 `UPDATE_GOLDEN=1` 로만
테스트: `cargo test -p popeditor-render` — 공격 입력·셰이핑 1초 상한, 줄바꿈 골든, image_fit(·_meta), scene(canvas 와 같은 수식)·image_src(폭탄·깨진 입력·fs 로더 없음)·raster·raster_shapes·encode(sRGB·띠 이음)·pdf·pdf_place(텍스트 추출·서브셋·윤곽선·mm), 스파이크(`SPIKE_OUT=<dir>`)
```

### 3-5. `app/src-tauri/src/fonts/CLAUDE.md`
```markdown
# app/src-tauri/src/fonts — 폰트 목록·업로드·레이아웃 (F11, F8·F9 줄바꿈)
역할: 내장·업로드 폰트 목록 규칙, 업로드 검증, 폰트 바이트 캐시, 텍스트 레이아웃 명령·출력용 레이아웃 묶음이 바뀔 때 수정된다
설계: docs/design/render.md R1·R3·R4·R5 · docs/design/design-format.md F3·F4 · docs/design/baseline.md D6-1 · docs/nav-drafts/s6-structure.md §2-2(layout_bundle) · 명세 F11·F8·F9

공개 진입점: 명령 `fonts_list` · `fonts_upload`(raw 본문 + 헤더 `x-file-name`(퍼센트 인코딩)·`x-overwrite: 1`, 응답 `{status: saved|conflict, family, weight}`) · `fonts_delete({family, weight})` · `fonts_layout(texts[])`(요소마다 줄·fallback) · crate 안 `pub(crate) FontStore`(boot 가 manage)·`FontStore::bytes(family, weight)`·`builtin_file(name)`(popasset) · `layout_bundle(&FontStore, &Design) -> LayoutBundle{layouts(요소 순서, 텍스트 아니면 None), fonts: Vec<UsedFont{key, bytes, embeddable}>}`(export 만)

의존
- 들어오는 것: boot(명령·상태 등록)·export(`layout_bundle`)·jobs
- 나가는 것: storage(put_asset·resolve·원자적 쓰기)·popeditor-render(font_info·layout)·popeditor-core(Design·limits)
- 금지: 다른 기능 모듈 직접 참조(export 를 모름)

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·DTO·업로드 인자(헤더 정리·content-length 사전 거부)·종단 한 줄·layout 재수출 |
| builtin.rs · check.rs | 내장 폰트 `include_bytes!`(resources/fonts) 목록 / 업로드 검증(크기 → 형식·매직 → font_info → 패밀리 규칙 → 내장 이름)·파일 이름 정리 |
| store.rs | `fonts/index.json`(손상 시 `.corrupt` 보존)·업로드(락 밖 put_asset → 락 안 commit)·삭제 (인라인 테스트 포함 492줄 — 늘릴 때 테스트 분리) |
| cache.rs | 업로드 폰트 바이트 메모리 캐시(업로드·삭제 때 무효화, LRU 상한 없음 — 다시 볼 것) |
| layout.rs · layout_tests.rs | `fonts_layout`: spawn_blocking 안에서 검사(개수 ≤ elementsMax·글자 ≤ textMaxChars·size·width 는 limits.json) → 내장 6종 + 요청 패밀리 업로드 굵기 바이트(락은 store 안만) → render `layout`. 없는 패밀리는 대체 순서, `fallback=true`. 16ms 넘으면 Debug 한 줄 · `layout_bundle`: 저장된 시안의 텍스트 요소를 같은 검사·같은 함수로(폭 = 요소 w, canvas layoutMemo `inputOf` 와 같은 대응) + 런이 쓴 폰트 바이트(중복 없음)·포함 가능 여부 |

규칙
- 업로드 TTF/OTF 30MB 이하, 키는 sha256. 패밀리 이름은 name 테이블에서 — 빈 값·64자 초과·제어/bidi/제로폭 문자 → E_FILE_BROKEN
- 내장 패밀리 이름(대소문자 무시) → E_READONLY. 혼동 문자는 화면이 출처(업로드)를 함께 보여 구분
- 원래 파일 이름은 숨은 문자 `?` 치환·255자 정리본만 index·로그·오류에. 로그 문자열은 `{:?}`
- 폰트 파일 경로를 화면으로 보내지 않는다 — `popasset://builtin-fonts/<파일>`·`popasset://fonts/<키>` 만
- 매핑: FontError → E_FILE_BROKEN, 확장자·형식 → E_FILE_TYPE, 크기 → E_FILE_SIZE, 없는 항목 삭제 = 성공. 레이아웃: 개수 E_TOO_MANY, 범위 E_RANGE, render InvalidInput → E_FORMAT(lineHeight), NoFont·BrokenFont → E_FILE_BROKEN(fault)
- 편집기·출력(F9)은 같은 render `layout` 과 같은 폰트 목록을 쓴다(`fonts_layout`·`layout_bundle` 은 검사·폰트 모으기를 공유, 새 규칙 금지)
- 실패 로그(D6-1): 업로드 손상은 입력 거부 INFO+원인, index 쓰기 실패 E_SAVE ERROR+원인, 인자 거부도 종단 한 줄. index 읽기 복구·부수 정리 실패만 자리 WARN

테스트: `cargo test -p popeditor fonts` — T11.1 목록, T11.3 형식·손상·크기·내장 이름·덮어쓰기·삭제·index 손상·저장 실패 · T9.8 골든 layout 일치·`layout_bundle` 이 `fonts_layout` 과 같은 줄·상한 거부·대체 폰트
```

### 3-6. `app/src-tauri/src/projects/CLAUDE.md`
```markdown
# app/src-tauri/src/projects — 프로젝트 저장·열기 (F10, F7 대화 기록·되돌리기)
역할: 프로젝트 폴더 배치·생성·자동 저장·목록·열기·이름 변경·삭제·최신 프리셋 재적용·대화 기록·되돌리기 흐름, 다른 모듈에 내주는 읽기가 바뀔 때 수정된다(형식·refit 규칙은 core)
설계: docs/nav-drafts/s4-structure.md §1-1·§6 · s5-structure.md · s6-structure.md §2-2(export 읽기) · docs/design/design-format.md F3·F4·F7 · 명세 F7·F10·F14(저장 기본 글)

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `projects_create(request, language)`·`projects_save_design`·`projects_rename`·`projects_reapply`·`projects_list`(`[{id, meta|null}]`)·`projects_open`(없음 → null)·`projects_delete`(없음 = 성공)·`projects_history`(`{chat, canUndo}`|null)·`projects_record_edit(id, record)`·`projects_undo`(Design|null) · `ProjectStore`(boot manage, 시작 때 `.new-*`·`.del-*` 정리) · `read::open_for_export(store, id)`·`read::asset(store, id, key)`(export 만)

의존
- 들어오는 것: boot · export(`read` 만)
- 나가는 것: storage(원자적 쓰기·`id::fresh`·`tmp::copy_asset`·`AssetKey`·`allowed_ext`)·popeditor-core(ProjectMeta·Design·history·validate·refit·validate_file_safe_name)·limits·error(`Lang::from_arg`·`text_in`)
- 금지: presets·jobs·assets·templates·export 참조(프리셋 복사본·시안·첨부 메타는 화면이 넘기고 core 로 다시 검증)

| 파일 | 역할 |
|---|---|
| mod.rs · commands.rs · commands_tests.rs | 상태·재수출 / 명령 경계(spawn_blocking, 종단 로그 한 줄, 패닉 → E_IPC, 없는 id → null)·공용 도우미(`check_design`) |
| create.rs | 생성 규칙: 첫 줄 `language` 검사(ko·en 밖 → E_FORMAT field `language`, 폴더 만들기 전)·`CreateRequest`·`Attachment`·사전 검사·로고 키·기본 이름(프롬프트 앞 20자, 비면 `L_DEFAULT_PROJECT` 의 만든 때 언어) |
| manage.rs · manage_tests.rs | list·open·delete 명령(열 때 복구·삭제 경합·링크 폴더) |
| store.rs · store_tests.rs | `projects/<id>/{project.json, design.json, chat.json, undo.json, assets/}` 읽기·쓰기·목록·손상 격리·삭제 |
| store_fs.rs | 일반 파일만(symlink_metadata) `take(max+1)` 읽기, 실패 로그는 분류만 · `write_json(max)` 넘으면 E_FILE_SIZE · id 형식(소문자 hex 16) |
| read.rs | export 에 내주는 읽기: 열기는 `projects_open` 과 같음(canvas 불일치면 refit 뒤 design.json 다시 씀) / 자산 바이트(png·jpg·svg 키만, 링크·폴더 링크 거부, `attachmentImageMaxBytes` 까지, 손상 E_FILE_BROKEN fault). `read_bytes` 는 store_fs 확인 순서의 복제 — 세 번째 바이트 읽기가 생기면 store_fs 로 합침 |
| history.rs · history_tests.rs | chat·undo 저장소: 읽을 때 정규화·잘못된 항목 WARN 후 버림, 500줄 상한, 쓰기 함수는 `&MutexGuard` 인자 |
| edit.rs · edit_tests.rs | `projects_history`·`record_edit`(평평한 태그, provider id `[a-z0-9-]{1,32}`)·`undo`(없거나 깨짐 E_FORMAT) |

규칙
- id 는 형식 검사 뒤에만 경로 조립. 링크인 폴더는 목록·열기에서 제외. 형식 밖 id 는 로그에 남기지 않음
- 쓰기 순서: 생성 = `.new-<id>/` 에 자산 → design → project → rename / 수정 기록 = undo → design → chat → project / 재적용 = design → project, undo 지움
- 쓰기 전 바이트 상한 limits `designFileMaxBytes`·`chatFileMaxBytes`(넘으면 E_FILE_SIZE). 이름 1~60 + `validate_file_safe_name`, 같은 이름 허용
- 목록: project.json 만 읽음, updatedAt 최신 순, 손상은 맨 뒤 `meta:null`(삭제만). 자동 저장 실패 E_SAVE. 삭제는 `.del-<id>` rename 뒤 지우기
- 운영 코드에 한글 리터럴을 두지 않는다(F14 T14.9, `app/src/test/hangulLiterals.test.ts` 가 막음)

테스트: `cargo test -p popeditor projects` — T10.1~T10.6·T3.6·T7.2·T7.11(백엔드)·열 때 복구·삭제 경합·T14.8·T14.10 · read(열기 = projects_open, 자산 형식 밖·링크·상한)
```

### 3-7. `app/src-tauri/src/settings/CLAUDE.md`
기존 27줄에서 바뀌는 줄만 적는다(나머지 줄은 그대로 옮김 — 메인이 Write 로 전체 재작성할 때 이 세 줄만 바꾸고 표에 한 줄을 더한다. 결과 28줄).
```markdown
역할: `settings.json`(formatVersion 2: AI 구독 우선순위·쓰지 않음·연결별 모델·강도·기본 스킬 켜기 `skills.builtin`(F15)·일반 항목·사용량 표시 설정·마지막 출력 폴더 `export.lastDir`(F9))·`models-cache.json`(마지막 조회 모델 목록, 버려도 됨)과 `settings_*` 명령. 설정 항목·로그인·사용량·모델 조회 명령이 바뀔 때 수정된다
(공개 진입점 줄 끝에 더함) · `SettingsStore::get_last_dir()`·`set_last_dir(path)`(export 만)
- 들어오는 것: boot(lib.rs 명령 등록·창 테마·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)·skills(기본 스킬 켜기 읽기·쓰기만, 단계 5.6)·export(마지막 출력 폴더 읽기·쓰기만, 단계 6)
(표, skill_prefs 행 다음에 더함)
| export_prefs.rs · export_prefs_tests.rs | `ExportPrefs{lastDir}`: 칸 없음 → 없음, 모양이 다르거나 로컬 절대 경로(`platform::is_local_absolute`)·4096바이트 안이 아니면 없음 + WARN 한 줄(값 없음). `set_last_dir` 는 같은 검사 뒤 저장(밖·쓰기 실패 E_SAVE, 메모리는 이전 값). 폴더가 지금 있는지·기본 폴더 되돌림은 export 몫. 경로는 로그 금지 |
```
- 나가는 것에는 `platform(open_url·is_local_absolute)` 로 고친다. 테스트 줄 끝에 `· export_prefs(왕복·없는 칸·옛 파일·상대 경로·UNC)` 를 더한다.

### 3-8. `app/src/ipc/CLAUDE.md`
기존 26줄에서 바뀌는 곳만(결과 27줄 이하).
- 공개 진입점 첫 줄의 `skills(...)` 다음, `assets(...)` 앞에 더함:
```markdown
· `exporter`(백엔드 export — `export` 가 예약어라 묶음 이름만 다름, 파일은 export.ts: prepare(projectId) → `ExportPrep{name, w, h, formats, dpi, jpgQuality, folder, warnings}`|null · pickFolder() → `ExportFolder{path, reverted}`|null(취소) · openFolder() · run(projectId, formats, dpi, jpgQuality) → `ExportDone{files, failures, designWarnings, warnings}`|null · printImage(projectId) → `PrintImage{key, widthMm, heightMm}`|null(주소는 `assetUrl("tmp", key)`) — 경로를 보내는 함수는 없다)
```
- 규칙 첫 줄 "파일 1개 = 백엔드 모듈 1개. 함수는 묶음 안 동사" 끝에 `(묶음 이름 예외: export → exporter)` 를 더한다.
- 테스트 줄 끝에 `· ipc.export.test.ts(명령 이름·인자 모양·null)` 를 더한다.

### 3-9. `app/src/features/export/CLAUDE.md` (새)
```markdown
# app/src/features/export — 출력 화면 (F9)
역할: 저장된 시안의 미리보기·형식·DPI·JPG 품질·저장 폴더·내보내기·결과 파일 목록·인쇄 화면. 출력 화면 흐름·칸 규칙이 바뀔 때 수정된다(그리기·파일 쓰기·폴더 대화상자는 백엔드 export)
설계: 명세 F9(T9.5·T9.6·T9.10 화면)·F14 · docs/nav-drafts/s6-structure.md §4 · s6-precheck.md P0a(인쇄) · s6-review.md · docs/design/ui.md · 모양 참고 prototype/export.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `ExportScreen` 만(shell screens 가 씀, needsProject)

의존
- 나가는 것: ipc(`exporter` prepare·pickFolder·openFolder·run·printImage · projects.open · fonts.list·layout · assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·ui(Icon·messages·format·nav·NoProject·Modal)·domain(OutputFormat·DesignWarning·limits)
- 들어오는 것: shell
- 금지: 다른 feature import(새 간선 없음 — 대체 폰트 판정·크기 표기는 같은 식을 이 폴더에 둠, s6-review §1-4), `@tauri-apps/*` 직접, 경로를 백엔드로 넘기기(폴더는 대화상자로만), prototype

| 파일 | 역할 |
|---|---|
| ExportScreen.tsx · Export.module.css | 배치(머리 줄 + 편집으로 돌아가기·미리보기·설정 단·아래 버튼). `key={projectId}` 로 프로젝트가 바뀌면 처음부터. 미리보기 = projects.open → useFontDeps → useLayouts → DesignView, 대체 폰트 = 레이아웃 하나라도 fallback(생성 카드와 같은 식, 판정 전에는 내보내기 끔, 못 열면 false). 폴더 줄(되돌림 안내·고르기 실패). CSS 286줄 — 더하면 인쇄 모양을 Print.module.css 로 |
| useExport.ts | prepare → 초기값(프리셋 형식·DPI, 품질은 limits 기본). 폴더 고르기·열기·내보내기는 한 번에 하나(두 번 눌러도 한 번, 취소 없음). 늦은 응답은 세대 번호로 버림. 경고(시안 2종 + 대체 폰트)가 있으면 확인창 뒤 실행. run 이 null(프로젝트 사라짐)이면 NoProject. 함수 약 48줄 |
| FormatPicker.tsx · OutputFields.tsx · exportRules.ts | 형식 4개(PDF·.ai 는 페이지 상한이면 끄고 최소 DPI 안내) / DPI·JPG 품질 칸(즉시 E_REQUIRED·E_RANGE, JPG 미선택이면 품질 끔 — 보낼 땐 prep 값) / 기본값·범위·`pdfMinDpi`(core `preset_warnings` 와 같은 정수 식 — 바꾸면 Rust 셋도)·`activeFormats`·형식 순서 `FORMATS` |
| WarnConfirm.tsx · FileList.tsx | 경고 확인창(ui Modal) / 저장한 파일 이름·크기(첨부 목록과 같은 KB·MB 표기)·형식별 실패·출력 경고(W_FONT_FALLBACK·W_SVG_TEXT_FONT·W_FONT_OUTLINED)·폴더 열기 |
| PrintPanel.tsx · usePrint.ts · print.css | 맞춤(기본)·실제 크기(넘치면 왼쪽 위 기준 잘림 안내) / printImage → body 바로 아래 포털 영역에 그림 → load 뒤 `window.print()` 한 번(취소·프린터 없음은 조용히, 늦은 응답 버림, 그림 load 실패는 log.warn) / 전역 `@media print`(인쇄 영역 밖 body 자식을 모두 숨김 — 다른 화면에도 걸림) |

규칙
- 실제 크기 배율 `PRINT_MM_SCALE` 0.9375 는 Linux WebKitGTK 실측값(P0a)이고 모든 OS 에 쓴다. Windows WebView2 는 단계 7 에 실측해 정한다(s6-review Q3). 화면에서 OS 분기하지 않는다
- 범위 검사는 화면에서 즉시 하고 백엔드가 다시 한다(백엔드가 최종). 수치는 domain `limits` 만, 문구는 카탈로그·`formatError`, design 참조 고정
- 명세 F9 에 없는 칸은 목업에 있어도 만들지 않는다(만들 파일 미리 목록·진행 막대·취소 없음)

테스트: `npm test -- features/export` (Vitest, ipc 모의) — screen.test 15(T9.5 화면·대체 폰트 경고·늦은 응답 버림)·export.test 8(exportRules·OutputFields·FormatPicker·WarnConfirm, T9.6)·print.test 10(T9.10 화면: 맞춤·실제 크기·취소·한 번만) · 실제 프린터는 사용자 수동
```

### 3-10. `app/src/features/editor/CLAUDE.md`
기존 30줄. 바뀌는 줄 넷(줄 수 그대로 30).
```markdown
설계: (끝에 더함) · docs/nav-drafts/s6-structure.md §4-2(출력 버튼)
| EditorScreen.tsx · useEditorDialogs.ts · Editor.module.css | 3단 배치(왼쪽 전체 AI 대화 · 가운데 캔버스 · 오른쪽 요소 목록 위·속성 아래)·상단 막대(되돌리기·재적용·템플릿 저장·끝에 주 버튼 `출력`)·확인창 상태·알림 줄. 대화 칸에 `openSettings?.("skills")` 를 넘김 |
| useProject.ts | projects.open·history 불러오기(늦은 응답 버림, id 바뀌면 초기화)·canUndo·autosave 반환. `run`·`saveNow` 는 한 줄로 세워(serialize) 겹치지 않음 |
| useAutosave.ts · SaveStatus.tsx | 300ms 디바운스·maxWait 1초·세대 번호·30초 재시도·`run(action)` 직렬화(성공하면 action 중 변경 버리고 저장됨)·`saveNow()`(대기분·실패분을 지금 저장하고 이어지는 저장까지 기다림, 대기분 없으면 저장 없이 끝, 실패면 그 오류로 거부 — 재시도는 평소대로)·저장 시각은 `Date` 로 두고 / 저장 상태 글자가 그릴 때 `formatTime`(#22) |
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(확대·축소 없음). `출력` = `saveNow` 가 끝난 뒤 `navigate("export")`, 실패면 머물고 버튼만 다시 켬(상태줄이 오류), 그사이 편집기를 떠났으면 이동 안 함, AI 작업·이동 중 끔(F9)
```
- 테스트 줄의 `undo(T7.x)` 를 `undo(T7.x·출력 버튼 saveNow·실패 머묾·떠나면 이동 안 함)` 로 바꾼다.

### 3-11. 한 줄만 바꿀 것 · 바꾸지 않을 것
- `src-tauri/src/assets/CLAUDE.md` 의존 줄: `들어오는 것: boot·jobs·main(숨은 PDF 그리기 모드)·export(`TmpAssets::get` 만 — 인쇄 그림 지우기 전 첨부 키 확인)`.
- `src/shell/CLAUDE.md` 테스트 줄의 `T1.10` 을 `T1.10(편집·출력 needsProject, 출력 화면 등록)` 으로. 그 밖에는 바꾸지 않는다(새 화면 = 등록표 1줄 규칙 그대로 지켜짐).
- `src/features/CLAUDE.md`·`src/canvas/CLAUDE.md`: 바꾸지 않는다(export 폴더가 규칙대로 생겼고 canvas 는 그대로).
- storage·platform: 안내 파일을 새로 만들지 않는다. 루트 초안(§3-1)에 write_new·출력 경로 한도를 넣었다(Q4).
- `docs/structure.md`(documenter R1): 34행 → `` `crates/render`(popeditor-render) — 텍스트 레이아웃·그릴 항목(scene)·PNG/JPG 래스터·encode·PDF·출력 이미지 읽기·font_info·svg_clean, I/O 없음(render.md) · 의존: domain ``. 47행 → `` `export` — 출력 형식별 Exporter(PNG·JPG·PDF·.ai)·타일·파일 이름 묶음·출력 폴더·인쇄 그림(F9) · 의존: fonts(layout_bundle), projects(read), settings(last_dir), storage, platform, render, domain, assets(TmpAssets::get), boot(DataDir) — 예외 사유 baseline D3 ``. 43행 skills 의 dialog 줄에 "export 도 같은 크레이트(폴더 선택)".

## 4. 손대지 않아도 되는 것
- render `layout`·줄바꿈 규칙(R2)과 canvas 그리기. 출력은 같은 layout 을 쓰고(fonts `layout_bundle`), scene 수식이 canvas/svg.ts 와 두 벌인 것은 T9.8 비교 시험이 지키는 의도된 이중 구현이다.
- `Exporter` 트레이트(D4). 구현 둘(Image·Vector)로 4형식을 덮는다. `enum` + match 로 바꿀 이득이 없다.
- projects store.rs·저장 형식, settings formatVersion(칸 추가라 버전 그대로), assets tmp 비우기 시점, CSP·capabilities(대화상자는 Rust 쪽만).
- `RUN_TURN` 전역 직렬화. 출력·인쇄가 동시에 메모리를 잡지 않게 하는 가장 단순한 방법이다. 화면이 내보내기와 인쇄를 따로 켜 두어도 백엔드가 줄을 세운다.
- handlers.rs(75줄, 명령 목록 예외)·lib.rs(244줄)·EditorScreen.tsx(240줄, `EditorBody` 66줄)·platform/mod.rs(321줄, 시험 분리 끝남).
- jobs·ai·skills·templates — 출력과 연결되지 않는다.

## 5. 단계 7 확인 목록에 더할 것 [제안]
- Windows WebView2 인쇄: `window.print()` 창, `@media print` 한 장, 실제 크기 배율(`PRINT_MM_SCALE` 이 Linux 값) [모름].
- Windows 경로 한도: 260 UTF-16 판정이 실제 쓰기 실패보다 먼저 걸리는지, OneDrive 로 옮겨진 문서 폴더의 기본 폴더 [모름 — cfg 시험만 있음].
- `export_open_folder` 의 ShellExecuteW 폴더 열기 · 폴더 대화상자(부모 창·시작 폴더) [모름].
- 16384² PNG·JPG 의 사용자 PC 시간·메모리 — Q1 에서 R4 줄을 정하면 그 줄로 본다.
- 실사용 수동: .ai 를 편집 프로그램에서 열어 벡터·텍스트 편집 1회(F9 가정), 실제 프린터.

## 6. 메인이 정할 질문
| # | 질문 | 권장 | 선택지 |
|---|---|---|---|
| Q1 | 출력 측정 로그(render.md R4 와 다름) | (a) | (a) R4 를 지금 구현에 맞춰 고침(명령 종단 한 줄 `formats= files= failed= bytes= ms=`) + 부족한 `px=`·`tiles=` 두 칸만 종단 줄에 더함 — 1발주, run.rs 는 +2줄이라 선분할 없이 들어감 · (b) 문서만 고침(지금 줄 그대로) · (c) R4 그대로 구현(형식마다 한 줄 + `job_scope`, fonts·outlined 포함) — run.rs 선분할 먼저, 2발주 |
| Q2 | export → assets·boot `DataDir` 간선(인쇄 그림 지우기) | (a) | (a) 문서(D5)만 지금 코드에 맞추고 구조 정리는 부채(다음 export 수정 때 `TmpAssets` 메서드로) · (b) 단계 7 전에 `TmpAssets::remove_unless_attached` 로 옮겨 두 간선 없앰(4파일 1발주) · (c) 앞 인쇄 그림을 지우지 않음(tmp 는 시작·종료 때 비움) — 간선은 없어지지만 한 세션 동안 인쇄 그림이 쌓인다(장당 최대 8192² PNG) |
| Q3 | Windows 인쇄 배율이 Linux 와 다르면 | (a) | (a) `export_print_image` 가 배율도 돌려줌(platform 안 `#[cfg]`, OS 분기 규칙대로) · (b) 화면 상수를 OS 감지로 나눔(화면 OS 분기 — 규칙 예외 필요) · (c) Windows 에서 실제 크기 인쇄를 끔 |
| Q4 | storage·platform 안내 파일 | (a) | (a) 만들지 않음, 루트 안내에 출력 관련 줄(§3-1) · (b) 새로 만듦(두 폴더 모두 파일 6~9개라 표가 도움 — 메인 작성 2건) |
| Q5 | 단계 7 전 처리 범위 | (a) | (a) R1(문서 정정) + R2(안내 파일)만, 선분할·중복은 트리거 때 · (b) + 중복 #3·#4 합치기(core `pdf_min_dpi`·`OutputFormat::ext/is_vector`, 1~2발주) · (c) 문서까지 모두 단계 7 뒤 |

## 7. 확인 못 한 것
- 시험을 돌리지 않았다: `cargo test --workspace`·`npm test` 통과 여부와 시험 수 [모름]. 위 시험 수는 `#[test]`·`it(` 개수 grep 이다 [실측].
- render 새 파일(scene·image_src·glyph·encode·pdf_text)의 함수 길이(50줄 상한)는 재지 않았다 [모름]. raster.rs·pdf.rs·run.rs 는 항목 목록만 봤다.
- `tests/spike_output.rs`(342줄)가 이제 tests/raster.rs·pdf.rs 와 겹치는지는 읽지 않았다. 지울 후보로 [추정].
- baseline D4·D6-1 본문과 s6-precheck.md 는 읽지 않았다(필요한 줄만 grep). 명세 F9 상태 줄은 확인하지 않았다.
- Windows 쪽 코드(platform/windows.rs `open_folder`·`check_output_path`)는 읽지 않았다.
