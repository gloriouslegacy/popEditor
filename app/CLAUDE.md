# app/ — popEditor Tauri 앱

역할: 화면(React, `src/`)과 백엔드(Rust, `src-tauri/`)를 담는 앱 전체. 레포 루트에는 앱 파일을 두지 않는다.
설계: docs/design/baseline.md(경계·공통 규칙) · docs/design/release.md(번들·업데이트·CI·스모크) · docs/design/design-format.md · docs/design/render.md · 화면 언어 명세 F14 · 가이드 명세 docs/spec/guide.md F16 · 공개 첫 화면 docs/spec/site.md F17 · 오픈 소스 고지 docs/spec/v030.md F27

공개 진입점
- `npm run tauri dev` 개발 실행 · `npm run tauri build` 설치 파일(서명 키 env 필요, 없으면 `-- --no-bundle`). 빌드는 1단계 완료 때만(사용자 결정)
- `shared/messages.{ko,en}.json` 오류·안내 문구 원천 두 파일(키 = 코드, 자리표시 `{name}`, 두 파일 키 집합·순서 같음, en 값에 한글 0 — `L_LANG_KO` 만 예외, T14.1). 새 키는 두 파일 같은 자리에 함께
- `shared/fixtures/` Rust·TS 공유 예제(지우지 않음) · `shared/limits.json` 수치 한계 단일 원천(E3 이후)
- `scripts/` — 스모크 `smoke.ps1`(Windows)·`smoke.sh`(Linux, CI 전용) · `latest-json.mjs`(릴리스 latest.json 조립·서명 공개키 검증, release.yml) · `guide/`(가이드 캡처·검사, 대상 `docs/guide` + `--dir` 없을 때 첫 화면 `docs/index.html`·`docs/en/` — 첫 화면 판정 `site.mjs`): `npm run guide:shots`(가짜 ipc 웹 빌드 + 헤드리스 Chrome, 캡처 WebP·누를 곳 `targets.js`) · `guide:check`(정적, `--dir`) · `guide:browser`(브라우저, 서버 루트 `docs/`, 태그 전 로컬) · `notices/`(F27): `npm run notices`(로컬 전용 — `package-lock.json` 운영 의존 + `cargo metadata` normal 간선 + `overrides.json`·`texts/`(원문 없는 크레이트 LICENSE, 커밋 해시 고정)·`app-assets.en.txt` → `src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt`, 결정적 출력·첫 줄 lock 지문, 라이선스 파일은 패키지 폴더 안 일반 파일만·256 KiB 상한) · `npm run notices:check`(지문만 비교, release.yml verify) · `npm run test:scripts`(node 시험). Chrome 은 `/usr/bin/google-chrome` 또는 env `CHROME`

의존
- 허용: `src/` ↔ `src-tauri/` 는 Tauri 명령으로만, 둘 다 `shared/` 를 읽기만
- 금지: `../prototype/` import·복사 import(모양은 손으로 다시 씀), 레포 루트에 새 설정 파일

테스트 명령(이 폴더에서)
- `npm ci` · `npm run typecheck` · `npm run lint` · `npm test` · `npm run test:scripts` · `npm run notices:check`
- `cd src-tauri && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

규칙
- 줄 수: TS/TSX·Rust 파일 350, 테스트 500, 함수 50(컴포넌트 80), CSS 300. 인라인 시험이 든 Rust 파일은 운영 줄(첫 `#[cfg(test)] mod` 앞) ≤350 + 파일 전체 ≤500 — 넘기 전에 `<x>_tests.rs` 로 옮김(`#[cfg(test)] #[path = "<x>_tests.rs"] mod tests;`)
- 버전 원천은 `src-tauri/Cargo.toml` 한 곳(개발 중 0.0.1). 올리면 `cargo check` 후 Cargo.lock 함께 커밋
- `package-lock.json`·`Cargo.lock`·`src-tauri/icons/` 는 커밋한다. `.vitest/`(vitest 캐시)는 커밋하지 않는다. 의존(lock)을 바꾸면 `npm run notices` 로 고지 파일을 다시 만들어 함께 커밋(안 하면 릴리스 verify 실패)
- 화면 문구는 한국어·English(F14) — 카탈로그 키로만. 운영 코드(TS·Rust)에 한글 리터럴 0(T14.9, `src/test/hangulLiterals.test.ts` 가 막음 — 허용은 AI 지시문 jobs/prompt.rs·edit_prompt.rs·skill_block.rs, 주석·시험·로그 매크로·`with_cause`·속성 제외). 백엔드 오류 params 는 문구 키·id·숫자만(T14.5)
- 가이드·고지 스크립트 출력에 절대 경로·개인 경로를 남기지 않는다(검사 폴더 기준 상대 이름)
- `src/domain/`(E4 이후 생김)은 이 안내 파일을 따른다. `src/domain/gen/` 은 ts-rs 생성물(손으로 고치지 않음)
