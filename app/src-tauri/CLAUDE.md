# app/src-tauri — Rust 백엔드 (Cargo 워크스페이스)
역할: 모든 외부 I/O(데이터 폴더·업데이트·OS·AI CLI·AI HTTPS·렌더). 앱 크레이트 모듈: boot(lib.rs)·error·redact·logging·platform·storage·assets·update·smoke·fonts·presets·settings·ai·templates·projects·jobs.
워크스페이스 멤버: `crates/core`(popeditor-core, 저장 형식·도메인 규칙·수치 한계) · `crates/render`(popeditor-render, 폰트 정보·SVG 정리·레이아웃·출력·이미지 축소)
설계: docs/design/baseline.md D3~D6·D6-1(실패 로그) · docs/design/release.md R2~R8 · docs/design/design-format.md(F7 포함) · docs/design/render.md · docs/design/ai-cli.md · docs/design/connect.md(단계 5.5) · docs/nav-drafts/linux-release.md(Linux) · docs/nav-drafts/s4-structure.md · docs/nav-drafts/s5-structure.md(단계 5) · docs/nav-drafts/s5-review.md(단계 5 끝 점검·5.5 결정) · docs/nav-drafts/s55-structure.md(단계 5.5) · docs/nav-drafts/s55-chatgpt-removal.md(ChatGPT 연결 제거) · docs/nav-drafts/s55b-structure.md(F14 두 언어) · docs/nav-drafts/s55b-review.md(5.5b 끝 점검·남은 분할 S3~S8)

공개 진입점
- 명령: `update_check`·`update_install` · `smoke_ready` · `fonts_list`·`fonts_upload`·`fonts_delete`·`fonts_layout` · `presets_list`·`presets_get`·`presets_save`·`presets_duplicate`·`presets_delete`·`presets_validate`·`presets_add_logo` · `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_enabled`·`settings_save_key`·`settings_delete_key`·`settings_unlock_keys`·`settings_set_model`·`settings_refresh_models`·`settings_set_general`·`settings_login`·`settings_login_cancel`·`settings_login_code`·`settings_logout`·`settings_open_link`·`settings_usage`·`settings_set_usage` · `templates_list`·`templates_save`·`templates_delete` · `assets_import`·`assets_paste`·`assets_clear_tmp` · `jobs_generate`·`jobs_edit`(작업 ID, Channel 이벤트)·`jobs_cancel` · `projects_create`·`projects_save_design`·`projects_rename`·`projects_reapply`·`projects_list`·`projects_open`·`projects_delete`·`projects_history`·`projects_record_edit`·`projects_undo` (이름 `<모듈>_<동사>`, 반환 `Result<T, AppError>`) · `app_version`(boot 소속). 등록은 lib.rs `commands()`
- `main` 첫 줄: 인자가 정확히 `--popeditor-pdf-draw` 하나면 숨은 PDF 그리기 모드(assets `pdf_child_main`)로 끝나고, single-instance·Tauri 는 그 뒤
- URI 스킴 `popasset://<영역>/<키>`(boot 등록, builtin-fonts → fonts, 그 밖 → storage::resolve). Windows 는 `http://popasset.localhost/<영역>/<키>`. 형식 밖 404·본문 없음
- boot `setup()`: log → `core::limits::check_all()`(실패면 ERROR 한 줄 후 Err) → updater → 데이터 폴더 → 상태(FontStore·PresetStore·SettingsStore(먼저 `models-cache.json` 을 ai 등록부로)·StatusCache·UsageCache·TemplateStore·TmpAssets·JobStore·ProjectStore) manage → tmp 비우기·참조 없는 로고 정리·프로젝트 `.new-*`·`.del-*` 정리 1회 → 백그라운드(`ai::keys::start_once` → 첫 상태 확인) → 끝에서 메인 창 생성(`create:false`, 저장된 테마 `settings::window_theme`). `RunEvent::Exit` 에서 사용량 조회 취소(`cancel_all`, 띄운 프로세스 0개)·tmp 비우기
- error: 두 문구 파일(`shared/messages.{ko,en}.json`) include · `Lang{Ko,En}`·`from_tag`(앞이 `ko` 면 ko, 화면 `pickLanguage` 와 같은 규칙)·`from_arg`(ko·en 밖 → E_FORMAT field `language`)·`text_in(lang, &str)`(en 없으면 ko, 둘 다 없으면 키)·`message_in(lang)`·`message()`(ko, 로그용) — 키 param 6종을 화면과 같은 규칙으로 해석. 저장 기본 글을 만드는 명령(presets_duplicate·templates_save·projects_create·assets_paste)은 `language` 인자
- `tauri.conf.json`(식별자 `io.github.gloriouslegacy.popeditor`, NSIS currentUser, updater, CSP: self·popasset·ipc만, `unsafe-*` 금지) · `Cargo.toml`(버전 원천, rust-version 1.92) · `resources/fonts/`(내장 폰트 6종 + OFL) · `resources/templates/builtin.json`(기본 10종 — 2026-12-09 사용자 승인, 이름은 문구 키) · `tests/fixtures/`(실측 벤치 입력)

의존
- 크레이트: 앱 → render → core. core·render 는 tauri·파일·시계 I/O 없음. 앱 직접 의존 추가분: sha2·getrandom·imagesize(헤더 크기만)·hayro·pdfium-render(동적 로드만, 정적 링크·내려받기 기능 끔)·reqwest·rustls(ring)·tokio(rt·time — ai/http 만)·base64(alloc 만)·platform 만 쓰는 windows-sys(UI 언어는 `Win32_Globalization`)·libc(Unix), dbus-secret-service·gtk(Linux)
- 안쪽 → 바깥 금지: error·redact 는 크레이트 안 모듈을 import 안 함(error 는 바깥 log 만), storage·update 는 smoke·fonts·presets 를 모름(boot 가 값·fn 포인터·상태 전달). smoke → error·storage. settings → (ai, storage), ai 는 storage·tauri 모름. jobs → ai(사용량은 `resume` 만)·settings(읽기)·presets·templates·assets·logging(`job_scope`). assets → platform·redact. projects → storage·core 만
- 다른 모듈은 `mod.rs` 의 `pub(crate)` 항목만(예외: assets `pdf_child_main` 은 `pub`). 기능 모듈끼리 가로 의존은 baseline D3 표에 있는 것만
- OS 분기는 `platform` 안 `#[cfg]` 로만(windows.rs·windows_cred.rs·other.rs(Unix 공통, 시험은 other_tests.rs)·linux.rs·linux_cred.rs, 다른 모듈에 `cfg(windows)`·`cfg(target_os)` 금지 — 테스트 본문의 unix 전용 검사는 예외)

규칙
- 플러그인 등록 순서: single-instance 첫 번째 → (setup 안) log → updater. capabilities 에 updater 권한을 넣지 않는다
- 데이터·로그 폴더 생성 실패: 원인을 실어 boot abort 한 줄(ERROR) → `platform::fatal_dialog`(E_DATA_DIR, setup 에서만, 설정을 읽기 전이라 OS 언어 `platform::os_language_tag`(Unix LC_ALL→LC_MESSAGES→LANG, Windows 사용자 UI 언어) → `Lang::from_tag` 로 ko/en 문구) → 종료 코드 1(스모크 모드면 대화상자 없이 표식 후 2)
- core·render 오류를 E_ 코드로 바꾸는 곳은 앱 명령 경계. 오류 params 의 경로는 데이터 폴더 기준 상대 경로만. 수치 상한은 `popeditor_core::limits::get().<필드>` 하나로만. 오류 params 는 문구 키·id·숫자만(화면용 한국어 글 금지, F14 T14.5)
- 파일 쓰기는 storage 의 원자적 쓰기만. 자산은 `put_asset`(sha256 키). 데이터 폴더에 `meta.json {formatVersion:1}`
- 외부 입력: 바이트는 raw invoke 본문(경로 금지), JSON 은 개수·길이 사전 검사. 무거운 일·자격 증명 호출은 `spawn_blocking`, 상태 락 밖에서. 믿을 수 없는 파서(PDF)는 자식 프로세스에서
- 로그 한 줄: `<RFC3339> <LEVEL> [s=<세션>] [j=<작업>] <target>: <msg>`, 포맷터에서 redact 후 줄바꿈 이스케이프. 사용자 문자열은 `{:?}`. 실패(D6-1): 번역 자리는 `.with_cause()`(사람 조치 뜻이면 `.fault()`), 종단이 `e.level()`·`e.for_log()` 한 줄. 락 포이즌은 `into_inner`, join 패닉은 오류로
- 스모크 환경변수·표식 JSON 필드는 추가만. 스모크 피드 URL 에 비밀값을 넣지 않는다
- 인라인 시험은 운영 줄 ≤350·파일 전체 ≤500 — 넘기 전에 `#[cfg(test)] #[path = "<x>_tests.rs"] <원래 가시성> mod tests;` 로 옮김. 동시에 도는 발주가 있으면 `cargo fmt --all`(쓰기) 대신 바꾼 파일만 rustfmt, 확인은 `--check`

테스트: `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` · 격리된 임시 키링·Xvfb 는 `dbus-run-session` 안에서 `cargo test -p popeditor --lib -- --ignored keyring`(또는 `xvfb-run -a … dialog`) · 실제 CLI 실측은 jobs 안내 파일
