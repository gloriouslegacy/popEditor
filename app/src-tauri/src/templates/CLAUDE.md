# app/src-tauri/src/templates — 기본·내 템플릿 (F4)
역할: 기본 10종 목록과 내 템플릿 저장·삭제 흐름이 바뀔 때 수정된다(템플릿 형식·변환 규칙은 core)
설계: docs/nav-drafts/s4-structure.md §1-1·§5 · docs/design/design-format.md F3 · 명세 F4·F14(저장 기본 글·Q5 기본 이름 키)

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `templates_list`·`templates_save(name, design, language)`·`templates_delete` · `TemplateStore`(boot manage)·`load(store, id)`·`candidates(store)`(자동 배정 후보, jobs 용)

의존
- 들어오는 것: boot·jobs
- 나가는 것: storage(원자적 쓰기·`id::fresh("templates", …)`)·popeditor-core(Template·normalize_template·from_design·Placeholders·validate_design)·error(`Lang::from_arg`·`text_in`)
- 금지: presets·projects·jobs 참조, 템플릿에 자산 저장(이미지·로고는 자리만)

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·DTO(이름·방향·기본 여부·design)·core 오류 → AppError |
| store.rs · store_tests.rs | `templates/<16hex>.json` 읽기(1MiB 상한)·쓰기·목록·삭제, 이름 중복. ID 는 `is_valid_id`(소문자 hex) 통과 뒤에만 경로로. `save` 첫 줄 language 검사(ko·en 밖 → E_FORMAT field `language`, 파일 안 씀) |
| builtin.rs | `include_str!` 로 `resources/templates/builtin.json`(기본 10종 배열) 읽기·검증(이름이 두 카탈로그의 키인지 포함), fit_to → apply_brand → conform 통합 테스트 |

규칙
- 기본 10종 = 세일·신상품·이벤트·층별안내·브랜드소개 × 세로/가로, ID `builtin-<sale|new|event|floor|brand>-<portrait|landscape>`, 기준 캔버스 1080×1920 / 1920×1080. 디자인은 사용자 승인본(앱 갤러리에서 확인, 2026-12-05 사용자 확정)
- 기본 10종의 `name` 은 문구 키 `L_TPL_BUILTIN_<KIND>_<ORIENT>`(화면이 그 언어로 표시, Q5). 디자인 안 견본 글은 그대로
- 기본 템플릿 수정·삭제 → E_READONLY. 이름 1~40(trim, 공백만 E_REQUIRED), 중복(내 템플릿 + 기본의 ko·en 두 글 — 키 문자열과는 비교 안 함, 대소문자 무시) E_DUP_NAME, 쓰기 실패 E_SAVE
- 저장은 language 검사 → core `from_design(id, name, design, &Placeholders)`(자리표시 6종 = `L_DEFAULT_TEXT_{TITLE,SUBTITLE,BODY,PRICE,REQUIRED,TEXT}` 의 그 언어 글, 저장 뒤 언어를 바꿔도 그대로) → `normalize_template`(색 대문자) → 검증. 손상·새 형식 파일은 목록에서 빼고 WARN
- 오류 params 경로는 데이터 폴더 상대(`templates/<id>.json`)만

테스트: `cargo test -p popeditor templates` — T4.1 10종·방향·이름 키 · T4.2 저장 → 목록 · T4.3 기본 삭제 거부 · T5.9 통합 · 기본 이름 ko·en 중복 거부 · T14.8(language 거부·파일 0)·T14.10(자리표시 두 언어)
