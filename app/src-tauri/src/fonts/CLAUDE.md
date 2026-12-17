# app/src-tauri/src/fonts — 폰트 목록·업로드·PC 폰트·레이아웃 (F11·F20, F8·F9 줄바꿈)
역할: 내장·업로드 폰트 목록 규칙, 업로드 검증, PC 폰트 훑기·복사(F20), 폰트 바이트 캐시, 텍스트 레이아웃 명령·출력용 레이아웃 묶음이 바뀔 때 수정된다
설계: docs/design/render.md R1·R3·R4·R5 · docs/design/design-format.md F3·F4 · docs/design/baseline.md D6-1 · docs/nav-drafts/s6-structure.md §2-2(layout_bundle) · docs/nav-drafts/s8-structure.md §4(PC 폰트 F20) · 명세 F11·F8·F9 · docs/spec/v020.md F20
공개 진입점: 명령 `fonts_list` · `fonts_upload`(raw 본문 + 헤더 `x-file-name`(퍼센트 인코딩)·`x-overwrite: 1`, 응답 `{status: saved|conflict, family, weight}`) · `fonts_delete({family, weight})` · `fonts_layout(texts[])`(요소마다 줄·fallback) · F20 `fonts_list_pc()` → `[{id, family, weight, hangul, variable}]`(경로 없음, 내장 패밀리(대소문자 무시)·내 폰트 (패밀리, 굵기) 겹침 제외, 부를 때마다 다시 훑음) · `fonts_copy_pc({id})` → `{family, weight}` · crate 안 `pub(crate) FontStore`·`PcFonts`(boot 가 manage)·`FontStore::bytes(family, weight)`·`builtin_file(name)`(popasset)·`builtin_data()`(내장 6종 바이트 — export 의 SVG 글자) · `layout_bundle(&FontStore, &Design) -> LayoutBundle{layouts(요소 순서, 텍스트 아니면 None), fonts: Vec<UsedFont{key, bytes, embeddable}>}`(export 만)
의존
- 들어오는 것: boot(명령·상태 등록)·export(`layout_bundle`·`builtin_data`)·jobs
- 나가는 것: storage(put_asset·resolve·원자적 쓰기)·platform(`font_dirs`·`open_font_file`)·popeditor-render(font_info·layout·font_scan·ttc_face)·popeditor-core(Design·limits)·sha2
- 금지: 다른 기능 모듈 직접 참조(export 를 모름)
| 파일 | 역할 |
|---|---|
| mod.rs | 명령·DTO·업로드 인자(헤더 정리·content-length 사전 거부)·종단 한 줄·layout·PC 명령 재수출 |
| builtin.rs · check.rs | 내장 폰트 `include_bytes!`(resources/fonts) 목록 / 업로드 검증(크기 `max_upload_bytes()` = limits `fontFileMaxBytes` → 형식·매직 → font_info → 패밀리 규칙(trim) → 내장 이름)·파일 이름 정리 |
| store.rs · store_tests.rs | `fonts/index.json`(손상 시 `.corrupt` 보존)·업로드(락 밖 put_asset → 락 안 commit)·삭제 |
| cache.rs | 업로드 폰트 바이트 메모리 캐시(업로드·삭제 때 무효화, LRU 상한 없음 — 다시 볼 것) |
| layout.rs · layout_tests.rs | `fonts_layout`: spawn_blocking 안에서 검사(개수 ≤ elementsMax·글자 ≤ textMaxChars·size·width 는 limits.json) → 내장 6종 + 요청 패밀리 업로드 굵기 바이트(락은 store 안만) → render `layout`. 없는 패밀리는 대체 순서, `fallback=true`. 16ms 넘으면 Debug 한 줄 · `layout_bundle`: 저장된 시안의 텍스트 요소를 같은 검사·같은 함수로(폭 = 요소 w, canvas layoutMemo `inputOf` 와 같은 대응) + 런이 쓴 폰트 바이트(중복 없음)·포함 가능 여부 |
| pc.rs · pc_walk.rs · pc_tests.rs | PC 폰트 훑기(F20): `font_dirs` → pc_walk 걷기(깊이 `pcFontDirDepthMax`·폰트 파일 수 `pcFontFilesMax`, 방어 상수 항목 200k·폴더 20k·20초, 폴더 링크 안 따라감, 파일 링크는 실제 경로가 읽는 폴더 안일 때만·같은 실제 경로 한 번) → `open_font_file` 로 먼저 열고 핸들 metadata 로 일반 파일·크기(`fontFileMaxBytes`) → render `font_scan`(`ttcFacesMax`, 파일당 16MiB `file_budget`·훑기 전체 256MiB `read_budget`) → Skip·Broken 뺌 → 정렬(한글 위 → 이름 대소문자 무시 → 굵기, 같은 (패밀리, 굵기) 처음 것) → `PcFonts` 세션 마지막 목록. 상한에 걸리면 멈추고 모은 목록. single-flight(동시 호출은 한 번만 훑음, 기다리는 쪽 상한 `WAIT_CAP` 25초 → 마지막 목록 + WARN `wait_cap`). id = sha256(실제 경로 + NUL + face) 앞 16hex. `PcFont` Debug 는 path 를 뺌. 로그는 이유별 개수만 |
| pc_commands.rs · pc_commands_tests.rs | `fonts_list_pc`(spawn_blocking 안 refresh → DTO, 겹침 비교는 패밀리 trim 뒤) · `fonts_copy_pc`: 빈 값·마지막 목록 밖 id → E_FORMAT(field `L_FIELD_FONT`), 이미 있는 (패밀리, 굵기) → 읽지 않고 성공, 아니면 먼저 열고 핸들 재검사(E_FILE_SIZE)·`take(max+1)` 읽기 → `ttc_face::extract`(E_FILE_BROKEN) → `FontStore::upload(<id>.<otf|ttf>, bytes, false)`(기존 검증 그대로, conflict = 성공). index `original_name` 은 `<id>.<ext>`(PC 파일 이름 안 남김). 종단 로그 `copy_pc result= bytes= ms=`(파일 이름·경로 금지, 패밀리 이름은 업로드 검증 원인에 이스케이프되어 들어갈 수 있음) |
규칙
- 업로드 TTF/OTF 30MB 이하(limits.json `fontFileMaxBytes`, PC 복사도 같은 값), 키는 sha256. 패밀리 이름은 name 테이블에서 — 빈 값·64자 초과·제어/bidi/제로폭 문자 → E_FILE_BROKEN
- 내장 패밀리 이름(대소문자 무시) → E_READONLY. 혼동 문자는 화면이 출처(업로드)를 함께 보여 구분
- 원래 파일 이름은 숨은 문자 `?` 치환·255자 정리본만 index·로그·오류에. 로그 문자열은 `{:?}`. PC 폰트 경로·파일 이름은 화면·로그·오류에 보내지 않는다(id 만)
- 폰트 파일 경로를 화면으로 보내지 않는다 — `popasset://builtin-fonts/<파일>`·`popasset://fonts/<키>` 만
- 매핑: FontError → E_FILE_BROKEN, 확장자·형식 → E_FILE_TYPE, 크기 → E_FILE_SIZE, 없는 항목 삭제 = 성공. 레이아웃: 개수 E_TOO_MANY, 범위 E_RANGE, render InvalidInput → E_FORMAT(lineHeight), NoFont·BrokenFont → E_FILE_BROKEN(fault). PC 복사: 오류 `file` = id(검증 단계는 `<id>.<ext>` — 화면은 패밀리 이름을 보일 것)
- 편집기·출력(F9)은 같은 render `layout` 과 같은 폰트 목록을 쓴다(`fonts_layout`·`layout_bundle` 은 검사·폰트 모으기를 공유, 새 규칙 금지)
- 위험: 멈춘 읽기(네트워크 마운트)에 걸린 훑기는 풀 수 없다 — 뒤 호출만 25초 뒤 풀리고(그동안 새로 고침마다 25초) 첫 호출의 블로킹 스레드는 남음(감시 스레드 없이 못 고침). 중간 폴더 링크 바꿔치기는 마지막 조각만 막음(같은 사용자 권한, 업로드 검증이 거름)
- 실패 로그(D6-1): 업로드 손상은 입력 거부 INFO+원인, index 쓰기 실패 E_SAVE ERROR+원인, 인자 거부도 종단 한 줄. index 읽기 복구·부수 정리 실패만 자리 WARN
테스트: `cargo test -p popeditor fonts` — T11.1 목록, T11.3 형식·손상·크기·내장 이름·덮어쓰기·삭제·index 손상·저장 실패 · T9.8 골든 layout 일치·`layout_bundle` 이 `fonts_layout` 과 같은 줄·상한 거부·대체 폰트 · T20.1 PC 목록(TTC·정렬·링크·상한·id·새로 읽기·single-flight) · T20.5 못 읽는 폴더·손상·FIFO·항목·읽기·시간·대기 상한 · T20.7 복사 경계(목록 밖·빈 값·이미 있음·TTC face·재검사·링크 바꿔치기·내장 이름·공백)
