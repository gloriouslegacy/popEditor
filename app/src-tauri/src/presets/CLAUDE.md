# app/src-tauri/src/presets — 프리셋 CRUD·로고 (F3)
역할: 프리셋 저장·복제·삭제 흐름과 로고 보관이 바뀔 때 수정된다(항목 규칙·검증 범위는 core)
설계: docs/design/design-format.md F3·F4 · docs/design/baseline.md D3·D5·D6-1 · 명세 F3·F14(저장 기본 글)

공개 진입점: 명령 `presets_list` · `presets_get`(없으면 null) · `presets_save`(→ {preset, warnings}) · `presets_duplicate(id, language)`(없으면 null) · `presets_delete`(멱등) · `presets_validate`(→ {errors, warnings, fileNameExample}) · `presets_add_logo`(E8b) · crate 안 `pub(crate) PresetStore`(boot manage)·`load(store, id)`(jobs 용)

의존
- 들어오는 것: boot(명령·상태 등록)·jobs(프리셋 읽기). projects 는 presets 를 참조하지 않는다(프리셋 복사본은 화면이 넘김, D3)
- 나가는 것: storage(원자적 쓰기·put_asset·resolve·`id::{new_id, fresh}`)·popeditor-core(Preset·normalize·validate·filename·copy_name·`limits::get()`)·popeditor-render(svg_clean)·error(`Lang::from_arg`·`text_in`)
- 금지: fonts·projects 등 다른 기능 모듈 참조(브랜드 폰트가 목록에 없으면 렌더가 대체)

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·DTO·core Invalid → AppError 매핑(`to_app_error`, params 는 카탈로그 자리표시 + `field` JSON 경로)·경고 W_*·종단 `Call::finish`. `fileNameExample` 의 프로젝트 자리 = 고정 토큰 `EXAMPLE_PROJECT` `{p}`(화면 `FormFields` 가 `L_PRESET_EXAMPLE_PROJECT` 로 바꿈 — 두 곳 같은 값, Q3) |
| input.rs | from_value 전 사전 검사(배열 개수·문자열 4096B), 범위·개수 params(`key_range`·`max_count` — core `Limits` 필드 match, min·max 는 정수 to_string)·원인 문자열 정리 |
| store.rs · store_tests.rs | `presets/<id>.json` 읽기(1MiB 상한)·쓰기·목록·삭제, 이름 중복, 저장·복제 흐름. 새 id 는 `storage::id::fresh("presets", …)`. 복제는 첫 줄 language 검사(ko·en 밖 → E_FORMAT field `language`, 잠금·읽기 전) → 접미사 `L_DEFAULT_COPY`·`L_DEFAULT_COPY_N`(`{n}`) 의 그 언어 글로 `copy_name`. 시험은 `#[path]` 로 store_tests.rs(`pub(super) mod tests` — input.rs·logos.rs 가 그 도우미를 씀) |
| logos.rs | 로고 PNG/JPG/SVG(정리본) → `presets/assets/`, 참조 없는 로고 시작 때 정리 (E8b) |

규칙
- 저장 순서: 사전 검사 → 잠금 → normalize → validate(core) → 이름 중복(trim·대소문자 무시) → 원자적 쓰기. 검증 범위·문구는 core·문구 파일에서만
- 형식이 맞아도 파일이 없는 id 로 저장하면 새 id. 목록에서는 손상·id 불일치·1MiB 초과 파일을 빼고 WARN, 단건 읽기 손상은 `.fault()`(ERROR)+원인
- 실패 로그(D6-1): 자리 로그 없이 원인 실음, `Call::finish` 한 줄. `presets_validate` 의 거부 목록은 정상 결과라 DEBUG
- 오류 params 경로는 데이터 폴더 상대(`presets/<id>.json`)만. 로그 문자열은 `{:?}`. 응답·params 에 화면용 한국어 글 없음(F14)
- 프리셋 수정·삭제는 기존 프로젝트를 건드리지 않는다(프로젝트는 복사본, F10). SVG 정리는 `popeditor_render::svg_clean` 만

테스트: `cargo test -p popeditor presets` — T3.1 복원 · T3.2 경계값·사전 검사 · T3.3 중복 이름 · T3.4 토큰 정리 · T3.5 복제 ko " 복사본 2"·en " copy 2"·손상 파일(Error+원인) · T14.8(language 거부)·T14.10 · T3.6(단계 4, projects)
