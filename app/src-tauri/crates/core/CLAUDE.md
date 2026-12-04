# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트 저장 형식, 검증 범위, 파일명 규칙, AI 와이어 정규화, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F6) · docs/design/baseline.md D3·D5

공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·Template·ProjectMeta·FontRef) · `validate_*`(`validate_file_safe_name` 포함)·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings` · `normalize_preset`·`copy_name` · `filename::{render, FileNameCtx}` · `ai_wire::{extract_json, parse, from_ai, apply_ops, summarize_diff}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · `refit`

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·export·fonts)·render 크레이트
- 나가는 것: serde·serde_json (ts-rs 는 TS 생성용)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로)

| 파일 | 역할 |
|---|---|
| design.rs | Design·Element(kind 태그)·Shape 타입 |
| preset.rs · template.rs · project.rs | 각 저장 파일 타입 + 각자 `impl Format`(파일 종류마다 v 따로), 정규화(trim·HEX 대문자) |
| validate.rs | limits.json 기반 범위·개수 검사, 안전 여백 판정. 오류 enum ↔ E_ 코드 1:1(문자열은 앱) |
| filename.rs | 토큰 치환, 금지·제어·보이지 않는 문자, Windows 예약 이름, 끝 점/공백, 길이 |
| ai_wire.rs | AI 응답 와이어 형식·정규화(범위 밖 값은 범위 안으로 고치고 로그)·F7 패치·차이 요약 |
| migrate.rs | `v` 확인·변환 체인·새 형식 거부(오류는 enum 만, 코드·문구는 앱이 매핑) |
| asset_key.rs | 자산 키 형식 검사(해시 계산은 storage) |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6(마이그레이션) 규칙대로
- 수치 한계는 `app/shared/limits.json` 에서만 읽는다(코드에 범위 숫자 금지)
- 저장 쪽은 normalize → validate → 저장 순서. 사용자 이름(프리셋·프로젝트)은 `validate_file_safe_name` 통과 필수
- 외부 JSON 경로(migrate 변환 단계·ai_wire)에 `unwrap`·`[]` 인덱싱 금지 — 첫 변환 단계를 넣을 때 `Step` 을 Result 반환으로 바꾼다
- 자산 키로 경로를 조립하는 쪽(storage·popasset)은 검증된 래퍼 타입만 받는다(E7)
- `app/shared/fixtures/design/v<N>/` 은 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 로 분리

테스트: `cargo test -p popeditor-core` (E4 이후 ts-rs 가 `app/src/domain/gen/` 갱신 — 생성물 커밋)
