# 단계 6 구조안 — 출력 (F9) (초안, architect 2026-12-16)

근거: 명세 F9(185~199행)·F8(T8.6 출력에 설명 없음)·F11(T11.2·T11.4 의 PDF 부분)·변경 위험 475행(인쇄 사전 확인) · render.md R1~R5 · baseline D1~D7 · design-format.md F2~F4 · 로드맵 머리말 8행(디코드 폭탄·SVG 필터·usvg 로더) · 모듈 안내(src-tauri·render·fonts·projects·assets·features·editor·canvas·shell·ipc) · s56-structure.md 꼴.
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 결정마다 **포기하는 것**을 적는다. 되돌리기 어려운 것은 **(되돌리기 어려움)** 으로 표시한다.

## 0. 결론 (메인이 읽을 칸)
- 백엔드는 새 모듈 `export` 를 둔다. baseline D3 표에 이미 이름이 있는 모듈이다. 그리기는 render 크레이트에 새 파일(scene·raster·encode·pdf 등)로 넣는다. render 에는 지금 layout 까지만 있고 scene·raster·pdf 는 **없다** [실측 `crates/render/src/` 9파일]. tiny-skia·krilla 는 dev 의존(스파이크)에만 들어 있다 [실측 Cargo.toml].
- 새 가로 의존은 넷이다: `export → projects`(읽기 둘), `export → settings`(`export_prefs` 만), `export → fonts`(D3 에 있음, 묶음 함수 하나 공개), `export → storage`(새 파일 쓰기·tmp). projects·settings·fonts 는 export 를 모른다. 순환은 없다.
- **출력 폴더는 화면이 경로로 넘기지 않는다.** OS 폴더 대화상자(`blocking_pick_folder`, skills 가 이미 씀 [실측 import_commands.rs:79])나 기본 폴더로만 정하고 settings 에 둔다. 웹뷰가 뚫려도 임의 경로에는 쓸 수 없다. 대신 화면에서 경로를 직접 입력할 수는 없다(목업의 입력 대화상자는 쓰지 않음).
- 시안은 화면이 넘기지 않는다. `projectId` 만 받고 백엔드가 디스크의 design.json 을 읽는다. 편집기 "출력" 버튼은 useAutosave `saveNow()` 로 대기분만 저장한 뒤 이동한다(e53a89e).
- 가장 비싼 문제: ① **인쇄(T9.10)는 두 OS 웹뷰에서 되는지 아직 모른다**(명세 475행) → 사전 확인 P0a 결과에 따라 방식과 발주가 바뀐다. ② 16384² JPG 는 띠 단위 인코딩이 [모름]이다. 전체 버퍼면 RGB 약 805MB → 사전 확인 P0b 와 사용자 질문 Q3. ③ platform/mod.rs 가 341줄이라 출력 도우미를 넣으려면 먼저 나눠야 한다 [실측].
- 구현 발주는 **19건**이다(백엔드 14 · 화면 5). 그 밖에 사전 확인 2건(runner)과 documenter 1건(D3 표·structure·nav 초안 반영)이 있다. 순서는 §9.

## 1. F9 칸별 — 있는 것 / 새로 만들 것
| F9 칸 | 이미 있는 것 [실측] | 새로 만들 것 [제안] |
|---|---|---|
| 형식 4종·기본 = 프리셋 출력 형식 | core `OutputFormat{Png,Jpg,Pdf,Ai}`·`Preset.outputs`(preset.rs:44) | 화면 형식 고르기, `export_run` 인자 검사 |
| 저장 폴더·기본·마지막 위치 | 폴더 대화상자 크레이트(tauri-plugin-dialog =2.8.4, Rust `blocking_pick_folder`) | `settings/export_prefs.rs`(마지막 폴더), 기본 폴더 계산(문서\popEditor·XDG 문서/popEditor·없으면 ~/popEditor) |
| JPG 품질 50~100·DPI 72~600(이번만) | limits `dpiMin/Max`(limits.json:9) | limits 새 키 `jpgQualityMin/Max/Default` |
| 파일명 규칙 치환 | core `filename::render(rule, ctx)`·`FileNameCtx{project,preset,date,n}`(filename.rs:50) | 치환값 금지 문자 → `_`(지금은 거부), 120자 초과를 별도 종류로(→ E_NAME_TOO_LONG), `{n}` 주석이 "타일 번호"로 잘못 적힘 → 충돌 번호로 고침 |
| 이름 충돌 `{n}`·`_2`·덮어쓰지 않음 | — | core 순수 함수 `export_names(…, exists)` + storage 의 "새 파일만" 원자적 쓰기 |
| PNG·JPG px·sRGB, 타일 `_r<행>c<열>` | render 에 png·jpeg-encoder 의존(image_fit 용), 스파이크 PNG(tests/spike_output.rs) | render `scene`·`raster`·`encode`(PNG 띠 흘려 쓰기 + sRGB 청크, JPG), 영역 그리기로 타일 |
| PDF mm·벡터 텍스트·서브셋·도형 벡터·이미지 원본 | 스파이크 PDF(krilla 0.8.2, CID·ToUnicode·서브셋 [실측 render.md R1]) | render `pdf`·`pdf_text`, SVG 이미지 벡터(krilla-svg [모름]) |
| .ai = 같은 PDF | — | export 에서 PDF 바이트에 확장자만 `.ai` |
| 5080mm 초과 → 그 형식 비활성 + `W_PDF_PAGE_TOO_LARGE` | core `preset_warnings`·`PdfPageTooLarge{min_dpi}`(validate.rs:205), 문구 ko·en [실측] | 화면이 DPI 를 바꿀 때 다시 계산(같은 식), 백엔드 `export_run` 재검사 |
| 쓰기 실패 E_SAVE + 만든 파일 목록 | E_SAVE 코드·문구 | `export_run` 이 부분 결과 `{files, error}` 반환 |
| 폰트 누락 → Pretendard + 경고 | render `layout` 대체 순서·`fallback`(layout.rs) | 화면 경고(생성 카드처럼 layouts 의 fallback) |
| 포함 금지 폰트 → 윤곽선 + 안내 | render `font_info` 의 Embedding(fsType) | pdf 에서 그 런을 윤곽선 경로로, 새 문구 `W_FONT_OUTLINED` |
| E_PATH_TOO_LONG | 문구 ko·en 있음 [실측 messages:35] · **error.rs 에 코드 없음** [실측 grep 0건] | error_codes 줄, platform 경로 길이 판정 |
| E_NAME_TOO_LONG(Linux 255바이트·120자) | **문구·코드 모두 없음** [실측] | 문구 ko·en, error_codes 줄, platform 판정 |
| 경고 배지 → 확인창 | core `design_warnings`(warnings.rs:23), `L_WARN_FALLBACK` | `export_prepare` 가 경고를 돌려주고 화면이 확인창 |
| 파일 목록(이름·크기)·폴더 열기 | `platform::open_url`(https 만 [실측 mod.rs:75]) | `platform::open_folder(path)`, 화면 목록 |
| 인쇄 + 용지에 맞춤/실제 크기 | — | P0a 결과에 따라(§4-3) |
| 출력 로그 한 줄(render.md R4) | logging `job_scope` | `[j=…] export: fmt= px= tiles= fonts= outlined= ms=` |
| 편집기 "출력" 버튼 | **없음** [실측 EditorScreen.tsx grep] · 목업 editor.html:176 `btn pri 출력` | EditorScreen 상단 막대에 주 버튼 |
| 출력 화면 | shell 등록표가 Placeholder [실측 screens.ts:34] | `features/export/` |

## 2. 백엔드 배치·의존 방향
### 2-1. 배치 결정
- 새 모듈 `app/src-tauri/src/export/` (D3 표 기존 행). 그리기는 render, 파일명·충돌 규칙은 core, OS 차이는 platform, 파일 쓰기는 storage 로 나눈다.
- 대안 비교(가장 단순한 안 먼저):
  - **A. projects 안에 출력 명령** → 버림. projects 는 "프로젝트 폴더 형식"이 바뀔 때 고치는 곳이다. 출력은 "형식 추가(V1)" 때 바뀐다. projects/store.rs 가 340줄이라 넣을 자리도 없다 [실측].
  - **B. 화면이 Design 을 넘김(export 는 projects 를 모름)** → 버림. 얻는 것은 화면에 보이는 값 그대로 출력된다는 점과 가로 의존 하나가 줄어든다는 점이다. 잃는 것: 큰 시안 IPC 전송, validate_design 재검사, 자산 키가 그 프로젝트 것인지 따로 확인, 그리고 화면에만 있는 미저장 값으로 출력되는 경로가 생긴다(T10 자동 저장과 엇갈림).
  - **채택 C. projectId 만 받고 projects 의 읽기 함수 둘을 쓴다.** 포기하는 것: 아직 저장 안 된 편집은 출력되지 않는다. 편집기 버튼은 저장을 기다린 뒤 이동하고, 탭 줄로 이동할 때는 dispose 의 flush 만 믿는다 [추정: 경합 창은 수백 ms].

### 2-2. 의존 (D3 표 `export` 행 교체안)
`export` | 출력 형식별 Exporter(V1)·타일·파일명 충돌·출력 폴더·인쇄 그림 | fonts(`layout_bundle`), projects(`read::open`·`read::asset` 읽기만), settings(`export_prefs` 만), storage(`write_new`·`tmp_assets_dir`·`put_asset`), platform(`open_folder`·`check_output_path`), render, domain(core filename·export_names·warnings·limits), logging(`job_scope`), error, tauri-plugin-dialog(명령 경계만) | 출력 형식 추가·파일명 규칙·인쇄 방식
- D3 에 더할 절: "(단계 6) 새 가로 의존: `export → projects`(읽기만), `export → settings`(`export_prefs` 만). projects·settings·fonts 는 export 를 모른다. 잠금 순서: projects 락은 읽는 동안만 잡고, 그리기는 락 밖에서 한다."
- D5 에 더할 줄: "출력 폴더(데이터 폴더 밖)는 export 만 쓴다. 쓰기는 storage `write_new`(덮어쓰지 않는 원자적 쓰기). 인쇄 그림은 `tmp/` 에 put_asset — tmp 소유는 assets 그대로, export 는 넣기만 한다(비우기는 기존 시점)."
- render 는 계속 tauri·std::fs·시계 없이 동작한다. 쓰기는 `impl Write` 로 받는다.

### 2-3. 파일 (무엇이 바뀔 때 수정되는가 · 예상 줄)
| 파일 | 수정되는 때 | 줄 |
|---|---|---|
| render `scene.rs` | Design + 레이아웃 → 그리기 목록(요소 변환 행렬·fit 사각형·글리프 런 위치) 규칙 | ~250 |
| render `path_d.rs` | path `d` 문법 해석(svgtypes, 호를 곡선으로)·rect radius·ellipse·line 도형 | ~130 |
| render `image_src.rs` | 이미지 디코드(헤더로 픽셀 상한 먼저)·SVG 를 usvg 로(파일 로더 끔) | ~200 |
| render `glyph.rs` | 글리프 윤곽 → 경로(raster 와 PDF 윤곽선이 함께 씀) | ~110 |
| render `raster.rs` | 그리기 목록 + 영역(띠·타일) → tiny-skia 픽스맵 | ~250 |
| render `encode.rs` | PNG 띠 흘려 쓰기(sRGB 청크)·JPG 인코딩 | ~180 |
| render `pdf.rs` · `pdf_text.rs` | 페이지·도형·이미지 / 폰트 임베드·서브셋·윤곽선 대체 | ~220 · ~170 |
| core `export_names.rs` | 형식 묶음의 파일 이름·`{n}` 충돌·`_2` 꼬리·타일 접미사(`exists` 를 인자로 받는 순수 함수) | ~150 |
| storage `new_file.rs` | 덮어쓰지 않는 원자적 쓰기: `create_new` 로 자리 잡기 → `.popeditor-tmp-*` 에 쓰기 → rename, 실패면 둘 다 지움 | ~90 |
| settings `export_prefs.rs` | settings.json 최상위 `export.lastDir` | ~60 |
| projects `read.rs` | 다른 모듈에 내주는 읽기(열기·자산 바이트 상한 읽기) | ~60 |
| platform mod·windows·other | 폴더 열기·출력 경로 한도(Windows 경로 260 UTF-16 / Unix 이름 255바이트·경로 4096) | +60 |
| export `mod.rs` | 명령·DTO·종단 로그 | ~200 |
| export `folder.rs` | 기본 폴더·마지막 폴더·대화상자 | ~90 |
| export `inputs.rs` | 프로젝트·폰트 묶음·이미지 바이트 → scene | ~150 |
| export `exporter.rs` | Exporter 트레이트 + PNG·JPG·PDF(+.ai 는 확장자만 다른 PDF) | ~200 |
| export `run.rs` | 형식 순회·타일·이름·쓰기·부분 실패·측정 줄 | ~180 |
| export `print.rs` | 인쇄 그림 만들기·인쇄 창 열기(P0a 결과) | ~120 |

- Exporter 트레이트는 baseline D4 가 "F9 착수 때 지금 도입"으로 정했으므로 따른다. 구현체는 4종이고 .ai 는 Pdf 구현에 확장자만 달리 준다. 대안 `enum Format` + match 한 곳 — 코드는 줄지만 D4 를 바꿔야 한다. 이득이 작아서 제안하지 않는다.

## 3. IPC 명령 (`export_<동사>`, 반환 `Result<T, AppError>`) [제안]
| 명령 | 인자 | 반환 | 오류 |
|---|---|---|---|
| `export_prepare` | `{projectId}` | `{name, w, h, formats, dpi, jpgQuality, folder: {path, reverted}, warnings} \| null` — 없는 id·형식 밖 id 는 null(projects 규칙과 같음), folder 는 표시용 전체 경로 + 되돌림 여부 | 손상 E_FILE_BROKEN |
| `export_pick_folder` | — | `ExportFolder \| null`(`{path, reverted}`, 취소 null) — 고르면 settings 에 저장 | E_FORMAT(field `L_FIELD_EXPORT_FOLDER`) |
| `export_run` | `{projectId, formats: OutputFormat[], dpi, jpgQuality}` | `ExportDone \| null` = `{files: [{name, bytes}], failures: [{format, error}], designWarnings, warnings}` — warnings 는 `W_FONT_FALLBACK`·`W_SVG_TEXT_FONT`·`W_FONT_OUTLINED`, 쓰기 실패여도 만든 파일은 files 에 남긴다. 앱 전체에서 한 번에 하나(실행 직렬화) | 인자 밖 E_RANGE(field `L_FIELD_DPI`·`L_FIELD_JPG_QUALITY`)·형식 0개·중복 E_FORMAT · PDF 5080mm 초과 E_RANGE(field DPI, 직접 호출만 닿음) · E_PATH_TOO_LONG · E_NAME_TOO_LONG · E_SAVE(번호 소진 포함) · E_IMAGE_PIXELS · E_FILE_BROKEN(자산 손상, fault) |
| `export_open_folder` | — | `()` — 현재 출력 폴더만 연다(경로 인자 없음) | 실패는 WARN 로그만, 화면 오류 없음 |
| `export_print_image` | `{projectId}` | `{key, widthMm, heightMm} \| null` — tmp 에 PNG(긴 변 `printImageMaxPx` 로 줄임, pHYs 비율). export_run 과 같은 실행 차례 | E_FILE_BROKEN |
- `export_print_open` 은 만들지 않는다(P0a 결과: 화면이 `window.print()`). 근거 커밋 1002901·366487e.
- 이 표는 구현(fa46cfe·366487e·1002901)에 맞춘 모양이다. 로그에는 오류 코드·원인만 남긴다(`for_log_code`, 경로·파일 이름 없음).
- 대화상자는 `spawn_blocking` 안에서, 메인 창을 부모로, `set_directory(지금 폴더)`. 발주 Goal 은 "skills 처럼 `blocking_save_file`" 이었지만, F9 는 **폴더 선택**이고 파일 여러 개를 한 번에 만든다. 그래서 `blocking_pick_folder` 로 한다(skills_import_folder 와 같은 호출).
- 진행 Channel 은 두지 않는다. 명세에 진행 표시·취소가 없다(Q4). `export_run` 은 spawn_blocking 한 번이다. 같은 프로젝트 출력이 동시에 오면 export 안의 Mutex 하나로 줄을 세운다.
- 오류 params: E_SAVE 의 `path` 는 **파일 이름만** 넣는다(데이터 폴더 밖 전체 경로를 로그에 남기지 않음 — 사용자 이름이 든 경로). 화면은 폴더 줄에 전체 경로를 이미 보인다.
- 측정: `export_run` 마다 작업 ID 를 만들어 `job_scope` 로 감싸고, 형식마다 R4 의 한 줄을 남긴다. 실패는 종단에서 한 줄(D6-1).
- 명령 수 6개(인쇄를 빼면 4개). 등록은 `handlers.rs` 에 줄을 더한다 [실측: 등록 목록은 handlers.rs `commands()`, 68줄].

## 4. 화면
### 4-1. 폴더 `app/src/features/export/` (의존: ipc·ui·canvas·domain, 다른 feature 는 쓰지 않음)
| 파일 | 수정되는 때 | 줄 |
|---|---|---|
| `ExportScreen.tsx` · `Export.module.css` | 배치(머리 줄 + `편집으로 돌아가기`·미리보기·설정 단·아래 버튼) | ~140 · ~200 |
| `useExport.ts` | prepare·run·폴더 고르기·폴더 열기 흐름, 늦은 응답 버림, 확인창 상태 | ~140 |
| `FormatPicker.tsx` · `OutputFields.tsx` | 형식 4개(PDF·.ai 비활성 사유) / DPI·JPG 품질 칸(즉시 E_RANGE, JPG 미선택이면 품질 끔) | ~80 · ~90 |
| `exportRules.ts` | 기본값·범위·PDF 최소 DPI 식(core 와 같은 식, limits `pdfPageMaxMm`) | ~60 |
| `FileList.tsx` · `WarnConfirm.tsx` | 저장한 파일(이름·크기 `formatBytes`) / 경고 확인창(ui Modal) | ~50 · ~50 |
| `PrintPanel.tsx` · `usePrint.ts` · `print.css` | 인쇄 버튼·맞춤/실제 크기·인쇄 전용 영역(@media print) | ~70 · ~70 · ~40 |
| `index.ts` | `ExportScreen` 만 내보냄 | ~3 |
- 미리보기는 projects 썸네일처럼 `projects.open` → `useFontDeps` → `useLayouts` → `DesignView` 로 그린다(canvas 규칙대로 design 참조 고정). 대체 폰트 경고는 생성 카드처럼 layouts 의 `fallback` 에서 구한다 [실측 VariantCard.tsx:39].
- `ipc/export.ts`(새 묶음, 함수 prepare·pickFolder·run·openFolder·printImage·printOpen) + `ipc/index.ts` 한 줄.

### 4-2. shell·편집기 연결
- `shell/screens.ts` 34행의 `component: Placeholder` 를 `ExportScreen` 으로 바꾼다(import 한 줄). needsProject·NoProject(T1.10)는 이미 있다 [실측].
- 편집기: EditorScreen 상단 막대 오른쪽 끝에 주 버튼 `출력`(`btn pri`, 목업 editor.html:176 모양)을 둔다. 누르면 useAutosave `saveNow()` 로 대기분만 저장한 뒤 이동한다(실패면 머묾·상태줄, 편집기를 떠났으면 이동 안 함, e53a89e). AI 작업 중에는 다른 상단 버튼처럼 끈다. EditorScreen 222줄 [실측] — 버튼 하나는 들어간다.
- 출력 화면의 `편집으로 돌아가기` → `navigate("editor")`.

### 4-3. 인쇄 (P0a 결과로 고름)
- (a) DOM `window.print()`: 화면이 인쇄 전용 영역에 `<img src=popasset://tmp/<key>>` 를 놓고 `@media print` 로 나머지를 숨긴 뒤 부른다. 맞춤 = `object-fit: contain`(한 장), 실제 크기 = `width: <widthMm>mm`.
- (b) Rust `Webview::print()`: 화면이 영역을 준비한 뒤 `export_print_open`. 장점은 OS 창을 여는 곳이 백엔드 하나라는 것이다(대화상자와 같음).
- 공통: 인쇄 그림 = 같은 scene 의 래스터(PDF 벡터 아님). 한 변은 limits 새 키 `printImageMaxPx`(제안 8192) 이하로 줄인다. 16384² 면 웹뷰 메모리가 약 1GiB 이기 때문이다. 포기하는 것: 큰 작품의 인쇄 선명도.

## 5. 줄 수 예산(350)·사전 분할
| 파일 | 지금 [실측 wc] | 단계 6 추가 | 조치 |
|---|---|---|---|
| platform/mod.rs | 341(인라인 시험 252행~) | +40 | **선분할**: 시험을 `mod_tests.rs` 로(B1, 순수 이동) |
| core limits.rs | 313 | +12(키 4) | 그대로(~325). 다음 키 추가 전에 시험 분리 후보 |
| projects/store.rs | 340 | 0 | 손대지 않음 — 읽기는 새 `read.rs` |
| fonts/mod.rs | 315 | +5(재수출) | 그대로. `layout_bundle` 본체는 layout.rs(130) |
| fonts/store.rs | 492(인라인 시험 포함) | 0 | 손대지 않음 |
| storage/assets.rs | 430 | 0 | 손대지 않음 — 새 쓰기는 `new_file.rs` |
| settings/store.rs | 251 | +5 | 그대로 |
| handlers.rs | 68 | +6 | 그대로(목록 데이터 예외, 메인 결정 2026-12-16) |
| editor/EditorScreen.tsx | 222 | +10 | 그대로 |
| render svg_clean.rs·svg_limits.rs | 465·446 | 0 | 단계 6 범위 밖, 기존 부채(단계 끝 점검 때) [실측] |
- render 새 파일 8개, 합계 ~1,500줄. 한 파일이 300줄을 넘을 것 같으면 발주에서 `_tests.rs` 를 먼저 뗀다.

## 6. 새 크레이트·npm
| 크레이트 | 쓰는 곳 | 라이선스 | 상태 |
|---|---|---|---|
| tiny-skia 0.12 | render raster | BSD-3-Clause [실측 Cargo.toml 주석] | dev → 본 의존으로 옮김. BSD 고지 필요 |
| krilla 0.8.x(기본 기능 끔) | render pdf | MIT OR Apache-2.0 [실측 주석] | dev → 본. 이미지 기능 이름은 [모름](P0b) |
| krilla-svg | PDF 안 SVG 벡터 | [모름] | P0b. 안 되면 SVG 는 DPI 래스터로 PDF 에 넣음(명세 변경 아님, "이미지 원본 해상도"의 SVG 해석) |
| resvg(usvg 와 같은 판) | 래스터 SVG 이미지 | Apache-2.0 OR MIT [추정] | P0b(usvg 0.50 은 이미 dev [실측]) |
| svgtypes | path `d` 해석 | Apache-2.0 OR MIT [추정] | usvg 가 이미 끌어옴 [추정] |
- 전이 의존(subsetter·skrifa·pdf-writer·flate2 등)의 라이선스와 MSRV 1.92 는 P0b 에서 `cargo metadata` 로 표를 만든다. 앱 크레이트에는 새 의존이 없다: 폴더 대화상자는 기존 dialog, 문서 폴더는 tauri `path().document_dir()` [추정: Windows 알려진 폴더(OneDrive 이동 포함), Linux user-dirs, 없으면 None → `~/popEditor`].
- npm: 없음.

## 7. 보안
- **쓰기 위치**: 폴더는 OS 대화상자·기본 폴더·settings 에 저장된 값으로만 정한다. 화면 인자로 경로를 받는 명령은 없다. settings 의 `export.lastDir` 는 `settings_set_general` 로 바꿀 수 없다(별도 칸). 읽을 때 절대 경로가 아니거나 폴더가 아니면 기본 폴더로 간다.
- **덮어쓰기·링크**: `create_new` 로 자리를 잡으므로 같은 이름 파일이나 링크가 있으면 실패한다 → 다음 `{n}`. 임시 파일도 `create_new` 로 만든다. 존재 확인과 쓰기 사이 경합은 자리 잡기가 막는다.
- **이름**: 치환값의 금지 문자는 `_` 로 바꾼다. 규칙 글자는 F3 저장 때 이미 검사됐지만 다시 검사한다. 확장자·타일 접미사를 붙인 최종 이름으로 120자·255바이트(Linux)·경로 길이(Windows)를 쓰기 전에 판정한다.
- **입력 크기**: design.json 은 projects 의 `designFileMaxBytes` 읽기 상한을 그대로 쓴다. 자산 바이트는 `attachmentImageMaxBytes` 상한으로 읽는다. 디코드 전에 헤더로 `attachmentImageMaxPixels` 를 검사한다. 로고에는 업로드 때 픽셀 상한이 없었다(로드맵 8행 보류분) → 출력 때 막는다. 넘으면 E_FILE_SIZE 가 아니라 `E_IMAGE_PIXELS{file, limit}` 로 출력을 멈춘다. 상한은 장당 `attachmentImageMaxPixels` + 합계 `exportImagesMaxPixels`(2억), 둘 다 헤더 사전 스캔(구현 4f84dd0 `export/inputs.rs`).
- **SVG**: 저장된 것은 정리본뿐이다. 그래도 usvg 는 `Options` 의 이미지·폰트 로더를 끄고(std::fs 안 탐) 그린 크기(캔버스 안)로만 래스터한다. 필터·패턴·마스크 CPU 상한은 svg_limits 의 사전 스캔에 출력용 상한을 더하는 안을 [제안]한다. 프로세스 안 타임아웃은 없다 [추정: 위험 남음 — 자식 프로세스 분리는 도입 조건 "출력 1회가 30초 넘는 SVG 신고 1건"].
- **메모리**: PNG 는 띠(예 1024행) 단위다. JPG 는 Q3. 이미지는 그린 크기로 줄인 사본을 띠 사이에 다시 쓴다.
- **로그**: 출력 폴더 전체 경로·파일 이름을 로그에 남기지 않는다(형식·px·수·ms 만). 오류 params 는 파일 이름만.
- **인쇄 그림**: tmp(데이터 폴더 안)에 put_asset → popasset `tmp` 영역. 앱 시작·종료 때 비운다. 새 인쇄 그림을 만들 때 앞 것 하나만 남기고 지운다(AI 첨부와 같은 키면 남김 — `TmpAssets::get` 으로 확인, 366487e). CSP 변경은 없다.

## 8. 사용자 질문 후보 (결과물이 달라지는데 F9 에 없는 것)
| # | 질문 | 권장 | 선택지 |
|---|---|---|---|
| Q1 | 인쇄 그림은 무엇으로? (P0a 뒤 확정) | (a) | (a) 같은 시안을 그림(래스터)으로 그려 웹뷰 인쇄 창 — 두 OS 공통, 작은 글자 선명도는 그림 해상도까지 · (b) PDF 파일을 OS 기본 PDF 앱으로 열고 사용자가 그 앱에서 인쇄 — 앱 인쇄 창 아님 · (c) 인쇄를 v0.1.0 에서 빼고 단계 7 뒤로 |
| Q2 | 형식 여러 개를 한 번에 낼 때 이름 충돌 번호 | (a) | (a) 한 번 내보내기의 파일이 모두 같은 번호(그 번호의 파일이 하나라도 있으면 다 같이 올림) · (b) 형식마다 따로(`_1.png` 와 `_2.pdf` 가 섞일 수 있음) |
| Q3 | 아주 큰 JPG(띠 인코딩이 안 되면) | (a) | (a) JPG 만 화소 상한(예 1억 화소) 넘으면 그 형식 비활성 + 안내 · (b) 막지 않고 시도, 메모리 부족이면 E_SAVE · (c) 띠 인코딩되는 C 라이브러리 크레이트를 들임(라이선스·빌드 부담) |
| Q4 | 내보내기 중 표시 | (a) | (a) 버튼만 `내보내는 중…` 으로 끄기, 취소 없음(명세대로) · (b) 진행 막대 + 취소(Channel, 작업 ID) |
| Q5 | 목업의 `만들 파일` 미리 목록 | (a) | (a) 만들지 않음 — 내보낸 뒤 `저장한 파일` 만(명세 출력 칸) · (b) 내보내기 전에도 이름 목록(충돌 반영, 명령 하나 추가) |
| Q6 | 마지막 폴더가 지워졌거나 못 쓰게 됐을 때 | (a) | (a) 기본 폴더로 되돌려 보여 줌(안내 없음) · (b) 그 폴더를 다시 만듦 · (c) 내보내기 때 E_SAVE |
| Q7 | `실제 크기` 인쇄가 용지보다 클 때 | (a) | (a) 한 장에 왼쪽 위 기준으로 찍고 넘치는 부분은 잘림 · (b) 가운데 기준으로 잘림 · (c) 실제 크기를 끄고 맞춤만 |
- 메인 결정으로 둘 것 [제안]: 마지막 폴더는 고를 때 저장한다(명세 "마지막 폴더를 설정에 저장"의 시점). JPG 품질·형식 선택은 기억하지 않는다(명세 기본값 그대로). 경고 확인창 문구. E_SAVE 의 경로 칸은 파일 이름. `printImageMaxPx` 8192.

## 9. 발주 분할표 (발주 1건 = 완료 기준 1개, 수정 파일 5개 이하 · 시험 파일 포함)
Note(모든 구현 발주 공통): 주석 처리한 코드·안 쓰는 코드·불필요한 주석을 남기지 않는다(2026-12-10 사용자 확정). 참고한 외부 앱 이름은 코드·주석·커밋에 쓰지 않는다. 새 문구는 ko·en 같은 자리에. 수치 한계는 limits.json. 파일 쓰기는 storage 원자적 쓰기만. 운영 코드에 한글 리터럴 금지(T14.9). 오류 params 는 키·숫자·파일 이름만.

| # | 역할 | 내용 · 완료 기준 | 파일(≤5) | 선행 | 병렬 | T |
|---|---|---|---|---|---|---|
| P0a | runner(또는 implementer 스크래치, 제품 코드 미반영) | Linux WebKitGTK 에서 `window.print()`·`Webview::print()` 가 GTK 인쇄 창을 여는지, @media print 로 그림 하나만·@page 크기·맞춤/실제 크기·취소 무오류 → 결과를 `s6-precheck.md`(메인 작성) | 없음 | — | P0b | T9.10 근거 |
| P0b | runner | krilla·krilla-svg·resvg·svgtypes 판 고정·MSRV 1.92·전이 라이선스 표, jpeg-encoder 띠 인코딩 가능 여부, 16384² PNG 띠 쓰기 release 시간·최대 메모리, tauri `document_dir()` Linux user-dirs 없음 동작 | 없음 | — | P0a | Q3 근거 |
| M1 | implementer(medium) | 새 코드·문구: E_NAME_TOO_LONG·E_PATH_TOO_LONG error_codes 줄, `W_FONT_OUTLINED`, 출력·인쇄 화면 문구 키(ko·en), `L_FIELD_DPI`·`L_FIELD_JPG_QUALITY` · 완료: 문구 대칭 시험 통과 | error.rs · messages.ko.json · messages.en.json · error_tests.rs | Q4·Q5 답 | B1·B3·B7·B8 | T14.5 |
| B1 | implementer(medium) | platform/mod.rs 인라인 시험 → `mod_tests.rs` 순수 이동 · 완료: 시험 수 같음 | platform/mod.rs · platform/mod_tests.rs | — | M1·B3 | — |
| B2 | implementer | `open_folder(path)`·`check_output_path(path) -> Result<(), PathLimit>` · 완료: 255바이트·한글·4096·Windows 260(cfg 시험) | platform/mod.rs · windows.rs · other.rs · other_tests.rs | B1 | B3~B9 | T9.9 |
| B3 | implementer | core: 치환값 `_`·길이 초과 별도 종류·`{n}` 주석 고침, `export_names(set, rule, ctx, exists)`, limits 키 `jpgQuality*`·`printImageMaxPx` · 완료: 충돌·`{n}` 없는 규칙·타일 이름·한글 단위 시험 | core filename.rs · export_names.rs(새) · lib.rs · limits.rs · shared/limits.json | Q2 답 | M1·B1 | T9.5·T9.7 |
| B4 | implementer | render `scene`·`path_d`(svgtypes): 변환·fit·도형·글리프 위치, aiNote 무시 · 완료: canvas/svg.ts 와 같은 수식 시험 | render scene.rs · path_d.rs · lib.rs · Cargo.toml · tests/scene.rs | P0b | B1~B3·B7~B9 | T8.6(일부) |
| B5a | implementer | render `image_src`: 헤더 픽셀 상한 → PNG/JPG 디코드, SVG 는 usvg(로더 끔) · 완료: 폭탄·깨진 입력·fs 로더 없음 시험 | image_src.rs · lib.rs · Cargo.toml · tests/image_src.rs | B4 | 위와 같음 | — |
| B5b | implementer | render `raster`·`glyph`·`encode`: 띠·영역 그리기, PNG sRGB 흘려 쓰기, JPG · 완료: 1080×1920 px·sRGB 청크·2×2 영역 이음 일치·스파이크 그림과 같은 글자 위치 | raster.rs · glyph.rs · encode.rs · lib.rs · tests/raster.rs | B5a · Q3 답 | 위와 같음 | T9.1·T9.4(그리기)·T9.8(그림) |
| B6 | implementer | render `pdf`·`pdf_text`: mm 페이지·서브셋·ToUnicode·윤곽선 대체·이미지 원본·SVG 벡터(P0b 결과) · 완료: 텍스트 추출·폰트 포함·업로드 TTF·381×677.3mm | pdf.rs · pdf_text.rs · lib.rs · Cargo.toml · tests/pdf.rs | B5b | 위와 같음 | T9.2·T11.2 |
| B7 | implementer | storage `new_file`: 덮어쓰지 않는 원자적 쓰기(쓰기 함수 받음) · 완료: 있는 이름·링크·중간 실패 정리 | storage/new_file.rs · new_file_tests.rs · storage/mod.rs | — | 모두 | T9.5(덮어쓰기 없음) |
| B8 | implementer | settings `export_prefs`(`export.lastDir` 읽기·쓰기, 절대 경로만) · 완료: 왕복·없는 칸·옛 파일 | settings/export_prefs.rs · _tests.rs · mod.rs · store.rs | — | 모두 | — |
| B9 | implementer | projects `read.rs`(open·asset 상한 읽기) + fonts `layout_bundle`(레이아웃 + 폰트 바이트 묶음) · 완료: 같은 입력에 `fonts_layout` 과 같은 줄 | projects/read.rs · projects/mod.rs · fonts/layout.rs · fonts/mod.rs · fonts/layout_tests.rs | — | 모두 | T9.8(줄 일치) |
| B10 | implementer | export 뼈대: `export_prepare`·`export_pick_folder`·`export_open_folder`, 기본 폴더(Q6) · 완료: 명령 시험·D3 의존만 | export/mod.rs · folder.rs · handlers.rs · lib.rs(mod 한 줄) | B2·B3·B7·B8·B9·M1 | H1 | T1.10 상당 |
| B11 | implementer | `export_run`: inputs·Exporter 4종·타일·이름·쓰기·부분 실패·측정 줄 · 완료: 4형식·2×2·충돌·한글·255바이트·5080mm 직접 호출 거부 | export/inputs.rs · exporter.rs · run.rs · run_tests.rs · mod.rs | B6·B10 | H2·H3 | T9.1~T9.7·T9.9 |
| B12 | implementer | 인쇄 백엔드(P0a 방식): `export_print_image`(+ `export_print_open`) · 완료: 상한 축소·tmp 키·mm | export/print.rs · mod.rs · handlers.rs | B11·P0a·Q1·Q7 | H4 | T9.10(백엔드) |
| H1 | implementer | `ipc/export.ts` + index + 시험(명령 이름·인자·null) | ipc/export.ts · ipc/index.ts · ipc/ipc.export.test.ts | M1(모양은 이 문서 §3) | B10~ | — |
| H2 | implementer | features/export 화면·미리보기·폴더·내보내기·파일 목록·폴더 열기(shell 등록은 H4) | ExportScreen.tsx · useExport.ts · FileList.tsx · Export.module.css · index.ts | H1 | — | T9.5(화면) |
| H3 | implementer | 형식·DPI·품질 칸·PDF 비활성·경고 확인창 · 완료: 경계값·비활성 사유·확인 뒤 진행 | FormatPicker.tsx · OutputFields.tsx · exportRules.ts · WarnConfirm.tsx · export.test.tsx | H2 | — | T9.6 |
| H4 | implementer | 연결: shell/screens.ts 등록 + 편집기 `출력` 주 버튼(저장 뒤 이동, AI 작업 중 끔) | shell/screens.ts · editor/EditorScreen.tsx · editor 시험 · shell/AppFrame.test.tsx | H2 | H3·H5 | T1.10 |
| H5 | implementer | 인쇄 UI(맞춤 기본·실제 크기·조용한 취소) | PrintPanel.tsx · usePrint.ts · print.css · print.test.tsx · ExportScreen.tsx | H2·B12 | H4 | T9.10(화면, 수동 확인 포함) |
| D1 | documenter | baseline D3 행·절·D5 줄, structure.md export·render 줄, `docs/nav-drafts/app-src-tauri-src-export.md`·`features-export.md` 초안 | docs 만 | B11 | — | — |

- 순서: P0a·P0b·M1·B1·B3·B7·B8·B9 동시(8개). render 줄은 B4 → B5a → B5b → B6 차례대로(Cargo.toml·lib.rs·Cargo.lock 을 같이 고침). B2 는 B1 뒤. B10 은 앞의 것이 다 끝난 뒤. B11 은 B6·B10 뒤. 화면은 H1 → H2 → H3·H4 → H5.
- T9.3(.ai 가 PDF 로 파싱)은 B11 시험에 넣는다. T9.8 은 B9(줄 같음)·B5b(그림)·기존 canvas 시험(줄 문자열)을 합쳐서 판정한다. render.md 끝 절의 "같은 함수 결과 비교" 방식이다.
- 실사용 수동 확인(사용자): .ai 를 Illustrator 에서 열어 벡터·텍스트 편집 1회(F9 가정), T9.10 실제 프린터. Windows 인쇄 창은 단계 7 [모름].

## 10. 손대지 않아도 되는 것
- render `layout`·줄바꿈 규칙(R2), canvas 그리기 — 출력은 같은 layout 을 쓴다.
- projects 저장 형식·store.rs, assets 의 tmp 비우기 시점, CSP, capabilities(대화상자는 Rust 쪽만).
- jobs·ai·skills — 출력과 연결되지 않는다.
