# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트·대화 기록 저장 형식, 검증 범위, 수치 한계, 파일명 규칙·출력 파일 이름 묶음, AI 와이어 정규화·수정 적용·변경 요약, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F7) · docs/design/baseline.md D3·D5 · docs/nav-drafts/s4-structure.md §1-1 · s5-structure.md · limits s4-review.md §13 · 스킬 상한 s56-structure.md §4-2 · 출력 이름 s6-structure.md §1·§7 · PC 폰트 상한 s8-structure.md §4-3(F20) · 고지 상한 s9-structure.md §4(F27)
공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·OutputFormat·Template·ProjectMeta·AssetInfo·FontRef·DesignWarning) · `limits::{get, check_all, Limits, LimitsError}` · `validate_*`·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings`·`design_warnings` · `normalize_*`·`copy_name(name, existing, suffix_one, suffix_nth)` · `refit` · `filename::{render, FileNameCtx}` · `export_names(set, rule, ctx, exists)`·`ExportFile{format, tile}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · AI 생성 `ai_wire` → `from_ai` → `apply_brand` → `conform` · `layout_differs` · 템플릿 `from_design`·`Placeholders`·`fit_to` · AI 수정 `edit_wire::{parse_ops, WireOps, EditWireError}` → `apply_ops::{apply_ops, OpsApplied}` · `diff::{summarize_diff, DesignChange…}` · `history`(ChatFile·ChatEntry·ChatResult·push_entry 등)

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·assets·fonts·boot·skills·export·notices)·render 크레이트
- 나가는 것: serde·serde_json. ts-rs 는 dev 의존(`cfg_attr(test, derive(ts_rs::TS))`)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로 — 출력 날짜 `{date}` 도 호출자가). 예외: `cfg(test)` 의 `ts_gen` 생성물 쓰기. 화면용 문구·언어 판정

| 파일 | 역할 |
|---|---|
| limits.rs · limits_tests.rs | `app/shared/limits.json` 을 `include_str!` 한 번·`OnceLock`. `check_all()` 빠진 키·틀린 타입·키 사이 관계 Err, `get()` 패닉 없음. 256KiB 는 jobs/prompt.rs 상한과 같은 값을 따로 가짐. 출력 키 `jpgQualityMin/Max/Default`·`printImageMaxPx`·`exportImagesMaxPixels`(단계 6) · PC 폰트 `pcFontFilesMax`·`ttcFacesMax`·`pcFontDirDepthMax`·`fontFileMaxBytes`(업로드·복사 30MB, F20) · 오픈 소스 고지 `noticesMaxBytes`(4MiB, F27). 운영 245줄 |
| design.rs · migrate.rs · asset_key.rs | Design·Element(kind 태그)·Shape(`Clone`)·`Align`(left·center·right serde enum — 목록 밖 값은 파싱 실패) / `v` 확인·변환 체인·새 형식 거부 / 자산 키 형식 |
| preset.rs · template.rs · project.rs | 저장 파일 타입 + `impl Format`, 정규화. `OutputFormat{Png,Jpg,Pdf,Ai}` 는 프리셋에 저장되는 값(되돌리기 어려움). preset `copy_name`. template `from_design(id, name, design, &Placeholders)`·`fit_to` |
| validate.rs · filename.rs · export_names.rs | 프리셋 범위·안전 여백·PDF 페이지 상한 경고(최소 DPI — 같은 식이 export run.rs·render pdf.rs·화면 exportRules.ts 에도, 바꾸면 넷 다) / 파일명 토큰·금지 이름, 치환값의 금지·서식 문자 → `_`, Windows 예약 이름·끝 점/공백·맨 앞 점 정리, 120자 넘으면 `NameTooLong` / 한 번 내보내기 묶음 이름: 형식 확장자·타일 `_r<행>c<열>`·`{n}` 충돌 번호(묶음 전체 같은 번호, `{n}` 없으면 `_2` 꼬리, 9999 넘으면 `TooMany`), 있는지는 호출자 `exists`. 오류 enum ↔ E_ 코드 1:1 |
| validate_design.rs · warnings.rs | 시안 범위·canvas==preset / 경고 requiredMissing·safeMargin |
| ai_wire.rs · from_ai.rs · from_ai_tests.rs | 생성 응답(1MiB)에서 JSON 추출·와이어 타입 / 정책 표대로 Design 으로. 와이어 타입에 `Debug` 없음 |
| brand.rs · conform.rs · refit.rs | 브랜드 폰트·로고 / role 별 템플릿 자리 짝짓기 / 균일 맞춤·`scale_element`. conform.rs 는 386줄(시험 포함) — 시험을 `conform_tests.rs` 로 나눌 것 |
| edit_wire.rs · apply_ops.rs · apply_ops_tests.rs | 수정 응답 ops(`shared/ai/edit.schema.json`) / `apply_ops(design, &WireOps, preset, attachments, id_seed)` — 없는 요소·모르는 값은 건너뜀, AI 는 새 이미지 추가 불가 |
| diff.rs · history.rs | 요소 id 로 짝지은 변경 16종 / chat·undo 파일 타입·정규화·500줄 상한 |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6 규칙대로. 수치 한계는 `limits::get()` 에서만(limits.json 키를 더하면 `Limits` 필드도, 화면 쪽 `domain.test.ts` `RUST_LIMIT_KEYS` 도)
- 저장 쪽은 normalize → validate → 저장. 외부 JSON 경로(migrate·ai_wire·edit_wire)에 `unwrap`·`[]` 인덱싱 금지
- 화면에 나가는 타입에 `derive(TS)` 를 붙이면 `ts_gen`(lib.rs) 에 `sync::<T>()` 한 줄 추가
- `app/shared/fixtures/{design,template,project,safe-area,ai-wire,chat,undo,layout}/` 는 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 또는 `*_tests.rs` 로 분리
테스트: `cargo test -p popeditor-core`(출력 이름: filename·export_names 의 충돌·`{n}` 없는 규칙·타일·한글 단위·예약 이름 — T9.5·T9.7). `app/src/domain/gen/` 이 낡으면 갱신 후 실패, 갱신본 커밋 후 재실행
