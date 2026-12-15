# popEditor — 프로젝트 규칙

AI 로 홍보물(포스터·배너) 시안을 만들고 편집·출력하는 Windows·Linux 데스크톱 앱(Tauri 2 + React/TS + Rust, Mac 은 가능성만 — 2026-12-09 사용자 확정). 공개 레포.
모듈 목록·폴더 배치는 `docs/structure.md`, 현황은 `docs/map.md`(자동 생성, 손으로 고치지 않음)가 원천이다.

## 문서 원천 (읽는 순서)
- `docs/mem.md`(세션 메모) → `docs/map.md` → `docs/structure.md` → `docs/roadmap.md` → `docs/spec/popeditor.md`(F1~F15, 500줄 — 새 F 는 새 파일) · `docs/spec/guide.md`(F16 실사용자 가이드) → `docs/design/`
- 요구사항 `docs/requirements/popeditor.md`, 설계 `docs/design/{baseline,release,design-format,render,ai-cli,connect}.md`, 구조 초안 `docs/nav-drafts/`
- 모듈마다 `CLAUDE.md`(30줄 이하, 전체 재작성만)가 역할·의존·파일 표·테스트 명령을 가진다. 작업 전 해당 폴더의 것을 먼저 읽는다
- 화면 디자인 기준은 `docs/design/ui.md`, 모양 참고는 `prototype/*.html`(2026-12-09 승인) — 앱에서 import·복사 금지(손으로 다시 씀)

## 일하는 방식
- 명세 F 에 없는 입출력·설정·진입점을 만들지 않는다. 결과물이 달라지는 결정은 사용자에게 묻고 답을 F 에 날짜와 함께 적는다
- 사용자 확정 사항은 문서에 `(YYYY-MM-DD 사용자 확정)` 으로 남기고 되돌리지 않는다
- 추측과 실측을 나눠 쓴다: `[실측]`·`[추정]`·`[모름]`
- 참고한 외부 앱의 이름·출처는 레포(코드·주석·문서·커밋 메시지)에 남기지 않는다. 그 조사 메모는 `docs/local/`(git 제외) 에만 둔다(2026-12-10 사용자 확정)
- 가장 단순한 안부터. 새 크레이트·npm 패키지는 라이선스 확인 후, 직접 구현이 짧으면 직접 구현

## 빌드·CI·릴리스 (사용자 결정)
- 로컬 검사만: `app/` 에서 `npm run typecheck`·`npm run lint`·`npm test`, `app/src-tauri/` 에서 `cargo fmt --all --check`·`cargo clippy --workspace --all-targets -- -D warnings`·`cargo test --workspace`
- `tauri build`·CI(`ci.yml`, workflow_dispatch 전용)는 단계 7 직전 수동 1~2회만
- 태그·릴리스는 F1~F11 완료 뒤 v0.1.0 한 번, 사용자 태그 승인 후. 릴리스에 실사용자 가이드 zip 첨부(F16, 2026-12-16 사용자 확정)
- 커밋·푸시 방식 → `docs/guides/run-policy.md` (2026-12-05 사용자 확정)

## 보안
- 서명 개인키·암호·API 키를 레포·채팅·로그·CI 출력에 두지 않는다. 공개키만 레포에
- 화면·로그의 API 키는 끝 4자리만(4자 이하면 전부 가림). 키는 OS 암호 저장소(Windows 자격 증명 관리자, Linux 시스템 키링 — 2026-12-09 사용자 확정) + CLI 실행 env 또는 앱의 HTTPS 요청 헤더로만(직접 연결, 2026-12-10 사용자 확정), 명령줄 인자·평문 파일 금지
- capabilities 에 updater 권한을 넣지 않는다. 스모크 피드 URL 에 비밀값 금지
- 외부 입력(업로드 바이트·SVG·폰트·CLI 출력)은 크기·개수 사전 검사, 애매하면 거부. AI CLI 는 권한 우회 플래그 없이 실행
- 받은 외부 코드·파일은 스크래치 폴더에서 읽기만, 실행 금지

## 코드 규칙 (공통)
- 줄 수: TS/TSX·Rust 350, 테스트 500, 함수 50(컴포넌트 80), CSS 300
- 주석 처리한 코드·안 쓰는 코드·불필요한 주석을 남기지 않는다(지우고 git 이력에 맡김, 2026-12-10 사용자 확정)
- 오류는 `E_` 코드 + `app/shared/messages.ko.json`(문구 단일 원천). 화면 문구는 한국어 — 단계 5.5b 부터 한국어·English 두 언어(요구사항 C15, 2026-12-15 사용자 확정), 새 문구는 그때 en 도 함께. 오류 params 의 화면에 보일 field 는 `L_FIELD_*` 키(2026-12-16 사용자 확정)
- 수치 한계는 `app/shared/limits.json` 단일 원천. Rust·TS 공유 예제는 `app/shared/fixtures/`(지우지 않음)
- 파일 쓰기는 원자적 쓰기만. OS 분기는 Rust `platform` 안 `#[cfg]` 로만
- TS 도메인 타입은 ts-rs 생성물(`app/src/domain/gen/`, 손으로 고치지 않음)
- 저장 형식·줄바꿈 규칙처럼 되돌리기 어려운 변경은 ADR(설계 문서 새 절) 먼저

## 커밋
- 메시지 `<영역>: <요약>`(영역 예: app·render·core·docs·ci), 한국어
- `package-lock.json`·`Cargo.lock`·`src-tauri/icons/` 는 커밋한다. 버전 원천은 `app/src-tauri/Cargo.toml` 한 곳
