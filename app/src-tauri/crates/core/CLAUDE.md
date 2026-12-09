# app/src-tauri/crates/core — 저장 형식·도메인 규칙 (popeditor-core)
역할: 시안·프리셋·템플릿·프로젝트 저장 형식, 검증 범위, 수치 한계, 파일명 규칙, AI 와이어 정규화, 형식 마이그레이션이 바뀔 때 수정된다
설계: docs/design/design-format.md(F1~F6) · docs/design/baseline.md D3·D5 · 단계 4 계획 docs/nav-drafts/s4-structure.md §1-1 · limits 통합 docs/nav-drafts/s4-review.md §13
공개 진입점: `lib.rs` 재수출만 — 타입(Design·Element·Preset·Template·ProjectMeta·AssetInfo·FontRef·DesignWarning) · `limits::{get, check_all, Limits, LimitsError}`(앱·core 공용 수치 한계) · `validate_*`(`validate_file_safe_name`·`validate_design` 포함)·`Invalid`·`InvalidKind`·`Warning`·`preset_warnings`·`design_warnings` · `normalize_preset`·`normalize_template`·`normalize_project`·`copy_name` · `refit` · `filename::{render, FileNameCtx}` · `migrate::{read::<T>, Format, Loaded, MigrateError}` · `asset_key::is_valid` · AI 시안: `ai_wire`(extract_json·parse_wire·WireError) → `from_ai`(AiFixes) → `apply_brand` → `conform`(ConformError) · `layout_differs` · 템플릿 `from_design`·`fit_to`

의존
- 들어오는 것: app 크레이트(presets·templates·projects·jobs·assets·fonts·boot)·render 크레이트
- 나가는 것: serde·serde_json. ts-rs 는 dev 의존(`cfg_attr(test, derive(ts_rs::TS))`)
- 금지: tauri·std::fs·프로세스·네트워크·시계·난수 직접 호출(시각·난수는 인자로). 예외: `cfg(test)` 의 `ts_gen` 생성물 쓰기

| 파일 | 역할 |
|---|---|
| limits.rs | `app/shared/limits.json` 을 `include_str!` 한 번·`OnceLock` 으로 `Limits`(키 전부 필드, camelCase↔snake_case). `check_all()` 은 빠진 키·틀린 타입을 Err 로(boot 가 시작 때 부름), `get()` 은 정상 빌드에서 패닉 없음(테스트가 보장) |
| design.rs · migrate.rs · asset_key.rs | Design·Element(kind 태그)·Shape 타입 / `v` 확인·변환 체인·새 형식 거부 / 자산 키 형식 검사(해시 계산은 storage) |
| preset.rs · template.rs · project.rs | 각 저장 파일 타입(Template `{v,id,name,design}`, ProjectMeta = 메타·프리셋 복사본·assets 맵·attachments) + 각자 `impl Format`, 정규화(trim·HEX 대문자). template 은 `from_design`(자리표시·이미지 비움)·`fit_to`(축별 비율, 글자·회전 요소는 작은 비율) |
| validate.rs · filename.rs | 프리셋 limits 범위·개수·안전 여백 / 토큰·금지·제어·예약 이름·끝 점/공백·길이. 오류 enum ↔ E_ 코드 1:1. validate.rs 의 `limits` 는 `limits::get` 별칭(preset·filename 이 씀) |
| validate_design.rs · warnings.rs | 시안 범위(`design_limits` = `limits::get` 별칭, from_ai·conform 이 씀)·ID 8 소문자 hex·HEX 색·path d 길이·허용 글자·자산 키·canvas==preset / 경고 requiredMissing·safeMargin(회전 외접 사각형, role background 제외, fixture `safe-area/`) |
| ai_wire.rs · from_ai.rs | AI 응답(1MiB 상한)에서 첫 JSON 객체 추출·와이어 타입·오류 단계(extract·parse·normalize) / 정책 표(design-format F5)대로 고치거나 버려 Design 으로, 첨부·로고 번호는 1부터. 와이어 타입에 `Debug` 없음(원문 로그 방지) |
| brand.rs · conform.rs | 제목·본문 폰트, 첫 로고를 고정 위치에(크기는 프리셋 미리보기와 같음) / 텍스트·이미지를 role 별 템플릿 자리와 짝지음(남는 것 버림, 도형·필수 문구는 남김, 텍스트 자리가 비면 그 안 실패)·5% 배치 차이 |
| refit.rs | 균일 맞춤(작은 비율·가운데·limits clamp·path d 숫자 비율 변환, 호 각·플래그 제외). `scale_element` 는 fit_to 와 공용 |

규칙
- JSON 필드는 camelCase. 모양 변경은 design-format.md F6 규칙대로(품은 형식 v 가 오르면 품는 파일 v 도). 수치 한계는 `limits::get()` 에서만(코드에 범위 숫자 금지, limits.json 키를 더하면 `Limits` 필드도)
- 저장 쪽은 normalize → validate → 저장 순서. 사용자 이름(프리셋·프로젝트)은 `validate_file_safe_name` 통과 필수
- 외부 JSON 경로(migrate 변환 단계·ai_wire)에 `unwrap`·`[]` 인덱싱 금지. 자산 키로 경로를 조립하는 쪽(storage·popasset)은 검증된 래퍼 타입만 받는다(E7)
- 화면에 나가는 타입에 `derive(TS)` 를 붙이면 `ts_gen`(lib.rs) 목록에도 `sync::<T>()` 한 줄 추가
- `app/shared/fixtures/{design,template,project,safe-area,ai-wire}/` 는 지우지 않는다. 테스트 포함 파일 500줄 넘으면 `tests/` 로 분리
테스트: `cargo test -p popeditor-core` — limits(모든 키·빠진 키 Err·틀린 타입) 포함. `app/src/domain/gen/` 이 낡으면 갱신 후 실패, 갱신본 커밋 후 재실행
