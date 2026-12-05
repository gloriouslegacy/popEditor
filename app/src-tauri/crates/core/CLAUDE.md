# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트 저장 형식, 검증 범위, 파일명 규칙, AI 와이어 정규화, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F6) · docs/design/baseline.md D3·D5 · 단계 4 계획 docs/nav-drafts/s4-structure.md §1-1
공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·Template·ProjectMeta·AssetInfo·FontRef) · `validate_*`(`validate_file_safe_name` 포함)·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings` · `normalize_preset`·`normalize_template`·`normalize_project`·`copy_name` · `filename::{render, FileNameCtx}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · (단계 4 예정) `ai_wire`·`from_ai`·`brand`·`conform`·`refit`·`validate_design`·`warnings`

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·export·fonts)·render 크레이트
- 나가는 것: serde·serde_json. ts-rs 는 dev 의존(`cfg_attr(test, derive(ts_rs::TS))`)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로). 예외: `cfg(test)` 의 `ts_gen` 생성물 쓰기

| 파일 | 역할 |
|---|---|
| design.rs | Design·Element(kind 태그)·Shape 타입 |
| preset.rs · template.rs · project.rs | 각 저장 파일 타입(Template `{v,id,name,design}`, ProjectMeta = 메타·프리셋 복사본·assets 맵·attachments) + 각자 `impl Format`(파일 종류마다 v 따로), 정규화(trim·HEX 대문자) |
| validate.rs · filename.rs | limits.json 범위·개수·안전 여백 / 토큰 치환·금지·제어·보이지 않는 문자·예약 이름·끝 점/공백·길이. 오류 enum ↔ E_ 코드 1:1(문자열은 앱). validate.rs 473줄 — 시안 검증은 새 파일로 |
| migrate.rs · asset_key.rs | `v` 확인·변환 체인·새 형식 거부(오류 enum 만) / 자산 키 형식 검사(해시 계산은 storage) |
| lib.rs `ts_gen` | TS 생성·낡음 검사 테스트(타입 목록 수동) |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6 규칙대로(품은 형식 v 가 오르면 품는 파일 v 도). 수치 한계는 `app/shared/limits.json` 에서만(코드에 범위 숫자 금지)
- 저장 쪽은 normalize → validate → 저장 순서. 사용자 이름(프리셋·프로젝트)은 `validate_file_safe_name` 통과 필수
- 외부 JSON 경로(migrate 변환 단계·ai_wire)에 `unwrap`·`[]` 인덱싱 금지 — 첫 변환 단계를 넣을 때 `Step` 을 Result 반환으로
- 자산 키로 경로를 조립하는 쪽(storage·popasset)은 검증된 래퍼 타입만 받는다(E7)
- 화면에 나가는 타입에 `derive(TS)` 를 붙이면 `ts_gen` 목록에도 `sync::<T>()` 한 줄 추가
- `app/shared/fixtures/{design,template,project}/v<N>/` 은 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 로 분리

테스트: `cargo test -p popeditor-core` — `app/src/domain/gen/` 이 낡으면 갱신 후 실패, 갱신본 커밋 후 재실행
