# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트 저장 형식, 검증 범위, 파일명 규칙, AI 와이어 정규화, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F6) · docs/design/baseline.md D3·D5

공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·Template·ProjectMeta·FontRef) · `validate_*` · `filename::render` · `ai_wire::{extract_json, parse, from_ai, apply_ops, summarize_diff}` · `migrate::read::<T>(Value)` · `refit`

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·export·fonts)·render 크레이트
- 나가는 것: serde·serde_json (ts-rs 는 TS 생성용)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로)

| 파일 | 역할 |
|---|---|
| design.rs | Design·Element(kind 태그)·Shape 타입 |
| preset.rs · template.rs · project.rs | 각 저장 파일 타입 |
| validate.rs | limits.json 기반 범위·개수 검사, 안전 여백 침범 판정 |
| filename.rs | 파일명 토큰 치환·금지 문자 |
| ai_wire.rs | AI 응답 와이어 형식·정규화(범위 밖 값은 범위 안으로 고치고 로그)·F7 패치·차이 요약 |
| migrate.rs | `v` 확인·변환 체인·새 형식 거부 |
| asset_key.rs | 자산 키 형식 검사(해시 계산은 storage) |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6(마이그레이션) 규칙대로
- 수치 한계는 `app/shared/limits.json` 에서만 읽는다(코드에 범위 숫자 금지)
- `app/shared/fixtures/design/v<N>/` 은 지우지 않는다

테스트: `cargo test -p popeditor-core` (ts-rs 가 `app/src/domain/gen/` 갱신 — 생성물 커밋)
