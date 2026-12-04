# app/src-tauri — Rust 백엔드 (Cargo 워크스페이스)

역할: 모든 외부 I/O(데이터 폴더·업데이트·OS·이후 AI CLI·렌더). 앱 크레이트 모듈: boot(lib.rs)·error·redact·logging·platform·storage(+assets)·update·smoke·fonts·presets.
워크스페이스 멤버: `crates/core`(popeditor-core, 저장 형식·도메인 규칙) · `crates/render`(popeditor-render, 폰트 정보·SVG 정리·이후 레이아웃·출력)
설계: docs/design/baseline.md D3~D6 · docs/design/release.md R2~R8 · docs/design/design-format.md · docs/design/render.md

공개 진입점
- 명령: `update_check`·`update_install` · `smoke_ready` · `fonts_list`·`fonts_upload`·`fonts_delete` · `presets_list`·`presets_get`·`presets_save`·`presets_duplicate`·`presets_delete`·`presets_validate`·`presets_add_logo` (이름 `<모듈>_<동사>`, 반환 `Result<T, AppError>`) · `app_version`(boot 소속)
- URI 스킴 `popasset://<영역>/<키>`(boot 등록, builtin-fonts → fonts, 그 밖 → storage::resolve). Windows 는 `http://popasset.localhost/<영역>/<키>`. 형식 밖 404·본문 없음
- boot setup: 데이터 폴더 → 상태(FontStore·PresetStore) manage → 참조 없는 로고 정리 1회(실패해도 시작은 계속)
- `tauri.conf.json`(식별자 `io.github.gloriouslegacy.popeditor`, NSIS currentUser, updater) · `Cargo.toml`(버전 원천) · `resources/fonts/`(내장 폰트 6종 + OFL)

의존
- 크레이트: 앱 → render → core. core·render 는 tauri·파일·시계 I/O 없음. 앱 직접 의존 추가분: sha2·getrandom·imagesize(헤더 크기만)
- 안쪽 → 바깥 금지: error·redact 는 아무것도 import 안 함, storage·update 는 smoke·fonts·presets 를 모름(boot 가 값·fn 포인터·상태 전달). smoke → error·storage
- 다른 모듈은 `mod.rs` 의 `pub(crate)` 항목만. 기능 모듈끼리 가로 의존은 baseline D3 표에 있는 것만(같은 작은 정리 함수라도 복사가 가로 의존보다 낫다)
- OS 분기는 `platform` 안 `#[cfg]` 로만(다른 모듈에 `cfg(windows)` 금지)

규칙
- 플러그인 등록 순서: single-instance 첫 번째 → log → updater. capabilities 에 updater 권한을 넣지 않는다
- 데이터 폴더 생성 실패: 로그 → `platform::fatal_dialog`(E_DATA_DIR) → 종료 코드 1(스모크 모드면 대화상자 없이 표식 후 2)
- core 검증 enum·MigrateError, render SvgError·FontError 를 E_ 코드로 바꾸는 곳은 앱 명령 경계
- 파일 쓰기는 storage 의 원자적 쓰기만(tmp 이름 pid-카운터). 자산은 `put_asset`(sha256 키, `AssetKey` 만 경로 조립). 데이터 폴더에 `meta.json {formatVersion:1}`
- 외부 입력: 바이트는 raw invoke 본문(경로 금지), JSON 은 from_value 전에 개수·길이 사전 검사. 무거운 해시·쓰기는 상태 락 밖에서
- 로그 한 줄: `<RFC3339> <LEVEL> [s=<세션>] [j=<작업>] <target>: <msg>`, 포맷터에서 redact 후 줄바꿈 이스케이프. 사용자 문자열은 `{:?}`
- 스모크 환경변수·표식 JSON 필드는 추가만. 스모크 피드 URL 에 비밀값을 넣지 않는다

테스트: `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace`
