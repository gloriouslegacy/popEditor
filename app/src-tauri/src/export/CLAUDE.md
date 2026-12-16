# app/src-tauri/src/export — 출력 (F9)
역할: 출력 형식별 쓰기(Exporter, V1)·타일·파일 이름 묶음·출력 폴더·인쇄 그림 흐름이 바뀔 때 수정된다(그리기는 render, 이름 규칙은 core, 경로 한도는 platform)
설계: 명세 F9(T9.1~T9.10)·F11(PDF 폰트) · docs/nav-drafts/s6-structure.md §2~§7 · s6-precheck.md(P0a 인쇄·P0b 크레이트) · s6-review.md · docs/design/render.md R1·R4 · baseline D3·D4(V1)·D5·D6-1

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `export_prepare(projectId)` → `{name, w, h, formats, dpi, jpgQuality, folder{path, reverted}, warnings}`|null · `export_pick_folder` → folder|null(취소) · `export_open_folder`(경로 인자 없음, 못 열면 WARN 만·성공) · `export_run(projectId, formats, dpi, jpgQuality)` → `{files[{name, bytes}], failures[{format, error}], designWarnings, warnings[{code, params}]}`|null · `export_print_image(projectId)` → `{key, widthMm, heightMm}`|null(그림 `popasset://tmp/<key>`, 인쇄 창은 화면 `window.print()`). 없는·형식 밖 id = null

의존
- 들어오는 것: boot(handlers.rs 등록·lib.rs `mod export`)
- 나가는 것: fonts(`layout_bundle`·`UsedFont`)·projects(`read::open_for_export`·`read::asset` 만)·settings(`get_last_dir`·`set_last_dir` 만)·storage(`write_new`·`put_asset`·`tmp::tmp_assets_dir`)·platform(`open_folder`·`check_output_path`·`is_local_absolute`·`LOCAL_DIR_EXAMPLE`)·assets(`TmpAssets::get` — 인쇄 그림 지우기 전 첨부 키 확인만)·boot `DataDir`(인쇄 그림 tmp 위치, D3 예외·부채)·render(scene·raster·encode·pdf·image_src)·core(`export_names`·`FileNameCtx`·`design_warnings`·limits)·tauri-plugin-dialog(folder.rs 만)·chrono(오늘 날짜)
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
테스트: `cargo test -p popeditor export` — T9.1~T9.7·T9.9(run_tests: 4형식·타일·묶음 충돌·이름 길이·PDF 상한·부분 실패·윤곽선 경고·로그에 경로 없음)·T9.10 백엔드(print_tests)·폴더(folder_tests)·입력(inputs_tests)·타일 영역(exporter)·명령 경계(mod) · 실제 프린터·.ai 를 편집 프로그램에서 열기는 사용자 수동
