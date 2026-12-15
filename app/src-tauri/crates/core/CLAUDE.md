# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트·대화 기록 저장 형식, 검증 범위, 수치 한계, 파일명 규칙, AI 와이어 정규화·수정 적용·변경 요약, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F7) · docs/design/baseline.md D3·D5 · docs/nav-drafts/s4-structure.md §1-1 · docs/nav-drafts/s5-structure.md · limits docs/nav-drafts/s4-review.md §13 · 스킬 상한 docs/nav-drafts/s56-structure.md §4-2
공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·Template·ProjectMeta·AssetInfo·FontRef·DesignWarning) · `limits::{get, check_all, Limits, LimitsError}` · `validate_*`·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings`·`design_warnings` · `normalize_*`·`copy_name(name, existing, suffix_one, suffix_nth)` · `refit` · `filename::{render, FileNameCtx}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · AI 생성 `ai_wire` → `from_ai` → `apply_brand` → `conform` · `layout_differs` · 템플릿 `from_design`·`Placeholders`·`fit_to` · AI 수정 `edit_wire::{parse_ops, WireOps, EditWireError}` → `apply_ops::{apply_ops, OpsApplied}` · `diff::{summarize_diff, DesignChange…}` · `history`(ChatFile·ChatEntry·ChatResult·push_entry 등)

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·assets·fonts·boot·skills)·render 크레이트
- 나가는 것: serde·serde_json. ts-rs 는 dev 의존(`cfg_attr(test, derive(ts_rs::TS))`)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로). 예외: `cfg(test)` 의 `ts_gen` 생성물 쓰기. 화면용 문구·언어 판정(사람이 읽는 기본 글은 앱이 카탈로그에서 골라 인자로, F14)

| 파일 | 역할 |
|---|---|
| limits.rs | `app/shared/limits.json` 을 `include_str!` 한 번·`OnceLock`. `check_all()` 빠진 키·틀린 타입·키 사이 관계(스킬: 요청 합계 < `PROMPT_DOC_MAX_BYTES` 256KiB·스킬 하나 ≤ 합계) Err, `get()` 패닉 없음. 256KiB 는 jobs/prompt.rs 상한과 같은 값을 따로 가짐(core 는 jobs 를 모름 — 한쪽을 바꾸면 둘 다) |
| design.rs · migrate.rs · asset_key.rs | Design·Element(kind 태그)·Shape(`Clone`) / `v` 확인·변환 체인·새 형식 거부 / 자산 키 형식 |
| preset.rs · template.rs · project.rs | 저장 파일 타입 + `impl Format`, 정규화. preset `copy_name`(접미사 글은 호출자가, `suffix_nth` 의 `{n}` 만 2·3… 으로 채움). template `from_design(id, name, design, &Placeholders)`(자리표시 6종 title·subtitle·body·price·required·text 는 인자, 시험용 ko 표는 `#[cfg(test)] TEST_PLACEHOLDERS`)·`fit_to` |
| validate.rs · filename.rs | 프리셋 범위·안전 여백 / 파일명 토큰·금지 이름. 오류 enum ↔ E_ 코드 1:1 |
| validate_design.rs · warnings.rs | 시안 범위(공통·텍스트·이미지·스타일 검사 함수로 나눔)·canvas==preset / 경고 requiredMissing·safeMargin |
| ai_wire.rs · from_ai.rs · from_ai_tests.rs | 생성 응답(1MiB)에서 JSON 추출·와이어 타입 / 정책 표대로 Design 으로. 와이어 타입에 `Debug` 없음 |
| brand.rs · conform.rs · refit.rs | 브랜드 폰트·로고 / role 별 템플릿 자리 짝짓기 / 균일 맞춤·`scale_element`. conform.rs 는 386줄(시험 포함) — 시험을 `conform_tests.rs` 로 나눌 것 |
| edit_wire.rs · apply_ops.rs · apply_ops_tests.rs | 수정 응답 ops(`shared/ai/edit.schema.json`) / `apply_ops(design, &WireOps, preset, attachments, id_seed)` — 없는 요소·모르는 값은 건너뜀(skipped), AI 는 새 이미지 추가 불가 |
| diff.rs · history.rs | 요소 id 로 짝지은 변경 16종 / chat·undo 파일 타입·정규화·500줄 상한 |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6 규칙대로. 수치 한계는 `limits::get()` 에서만(limits.json 키를 더하면 `Limits` 필드도, 화면 쪽 `domain.test.ts` `RUST_LIMIT_KEYS` 도)
- 저장 쪽은 normalize → validate → 저장. 외부 JSON 경로(migrate·ai_wire·edit_wire)에 `unwrap`·`[]` 인덱싱 금지
- 화면에 나가는 타입에 `derive(TS)` 를 붙이면 `ts_gen`(lib.rs) 에 `sync::<T>()` 한 줄 추가
- `app/shared/fixtures/{design,template,project,safe-area,ai-wire,chat,undo,layout}/` 는 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 또는 `*_tests.rs` 로 분리
테스트: `cargo test -p popeditor-core`. `app/src/domain/gen/` 이 낡으면 갱신 후 실패, 갱신본 커밋 후 재실행
