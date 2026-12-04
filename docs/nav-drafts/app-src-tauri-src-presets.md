# app/src-tauri/src/presets — 프리셋 CRUD·로고 (F3)
역할: 프리셋 저장·복제·삭제 흐름과 로고 보관이 바뀔 때 수정된다(항목 규칙은 core)
공개 진입점: 명령 `presets_list` · `presets_get` · `presets_save` · `presets_duplicate` · `presets_delete` · `presets_validate`(경고·파일명 예시) · `presets_add_logo` · crate 안 `pub(crate) fn load(id)`(projects·jobs 용)
의존: 들어오는 것 boot·jobs·projects(생성 때 복사) · 나가는 것 storage(JSON·put_asset)·popeditor-core(Preset·validate·filename)·popeditor-render(svg_clean) · 금지: fonts·projects 등 다른 기능 모듈 참조(가로 의존 없음 — 브랜드 폰트가 목록에 없으면 렌더가 대체)
| 파일 | 역할 |
|---|---|
| mod.rs | 명령·공개 항목 |
| store.rs | `presets/<id>.json` 읽기·쓰기·목록, 이름 중복 검사 |
| logos.rs | 로고 PNG/SVG(정리본) → `presets/assets/`, 참조 없는 로고 정리 |
테스트: `cargo test presets` — 경계값(15·16·16384·16385 등)·중복 이름·복제 이름 " 복사본 2"·재시작 복원
규칙: 검증 범위·문구 판단은 core·messages.ko.json 에서만. 프리셋 수정은 기존 프로젝트를 건드리지 않는다
규칙: SVG 정리는 `popeditor_render::svg_clean` 만 쓴다(직접 구현 금지 — assets 첨부와 같은 함수)
ADR: docs/design/design-format.md F3·F4 · docs/design/baseline.md D3·D5
