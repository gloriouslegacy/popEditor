# 구조 색인 (초안 — docs/design/baseline.md·release.md)

의존 방향: 화면 `shell → features → (ipc, ui, canvas, domain)` · 백엔드 `boot → 기능 모듈 → (storage, platform, ai) → domain`. 두 쪽 사이는 `app/src/ipc` ↔ Tauri 명령 하나뿐.
★ = 첫 구현 단계(F1 뼈대 + CI artifact, 릴리스 없음)에 만드는 것. 나머지는 해당 F 착수 때 폴더를 만든다.

## 레포
- ★`app/` — Tauri 앱 전체(화면+백엔드+스크립트) · 의존: 없음
- ★`app/shared/` — 오류·안내 문구 카탈로그 `messages.ko.json`·`messages.en.json` 두 파일(키 집합·순서 같음, Rust·TS 공용 데이터)(2026-12-15, 단계 5.5b) · 의존: 없음
- ★`app/scripts/` — Windows 스모크 `smoke.ps1`·Linux 스모크 `smoke.sh`(단계 7 직전)·피드 고정본 · 릴리스 `latest-json.mjs` · 가이드 `guide/`(캡처 capture·cdp·shots, 정적 검사 check, 브라우저 검사 browser — F16, 대상 `docs/guide`) · 오픈 소스 고지 생성·검사 `notices/`(rules·generate·check·overrides.json·app-assets.en.txt, `npm run notices`, F27, 대상 `app/src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt`, 구조안 nav-drafts/s9-structure.md §4) · 의존: 설치 파일·헤드리스 Chrome(가이드만), notices 는 cargo·node_modules(생성 때만)
- ★`.github/workflows/` — ci.yml(검사·빌드·스모크·artifact), release.yml(마지막 단계) · 의존: app
- `prototype/` — 버리는 목업, 제품 코드가 import 금지 · 의존: 없음
- `docs/guide/` — 실사용자 가이드 정적 페이지 ko·en(F16, 단계 7) + 공통 디자인 `theme.css`·글꼴 `fonts/`(F17) — GitHub Pages(main `/docs`)·릴리스 zip(CLAUDE.md 제외) · 의존: 없음(그림·targets.js 는 `app/scripts/guide` 생성물)
- `docs/index.html`·`docs/en/index.html`·`docs/site/` — 공개 웹 첫 화면 ko·en(F17, Pages 루트) · 의존: `docs/guide/` 의 theme·글꼴·그림을 읽기만(가이드는 이쪽을 읽지 않음)

## 화면 `app/src`
- ★`shell` — 앱 창 껍데기(사이드바·상태줄·업데이트 알림줄)·화면 전환 등록표·스모크 신호(F1, 공통 앱 창) · 의존: features, ipc, ui
- ★`ipc` — 백엔드 명령 래퍼·실패 로그(유일한 `@tauri-apps/*` 사용처) · 의존: domain
- ★`ui` — 공통 컴포넌트·토큰 CSS·메시지 포맷·화면 언어 상태·날짜/숫자 표기·자리 화면(Placeholder)(2026-12-15, 단계 5.5b)·상태줄 자리 계약 `statusSlot`(화면이 상태줄 왼쪽·오른쪽 자리에 내용을 끼움, 포털, F23·F28, v0.3.0) · 의존: 없음(shared JSON, react-dom)
- ★`features` — 화면별 폴더 묶음(아래), 서로는 `index.ts` 로만(순환 금지) · 의존: ipc, ui, canvas, domain
  - `home`(F1 첫 화면) · `projects`(F10) · `presets`(F3·F11 폰트 목록) · `generate`(F4·F5·F6) · `editor`(F7·F8) · `export`(F9) · `settings`(F2·F12·F13·F15, 큰 설정 창 AI·스킬·일반·정보 절·AiSection·SubCard·KeyCard·FreeCard·GeneralSection·AboutSection·`usage/`, 상태줄 배지 ConnBadge, 생성·편집기가 쓰는 연결 칩 ConnChip·ConnPopover·connChoice 규칙·providerError)
    - `features/settings/skills` — 스킬 절: 목록·검색·폼·추가 4경로·같은 이름 확인·스킬 목록 공유 상태(F15, 단계 5.6, 메인 결정 2026-12-15) · 의존: ipc, ui (settings 안)
    - `features/settings/skillPick` — 입력칸 `/`·`$` 팝업·칩·합계 초과 판정, `settings/index.ts` 로만 내보내 generate·editor 가 씀(새 feature 간선 없음) · skills → skillPick 참조 금지(순환)
- `domain` — TS 도메인 타입(시안·프리셋…) — Rust core 에서 ts-rs 로 생성한 `gen/` + limits(F3, design-format.md F1) · 의존: 없음(shared JSON)
- `canvas` — Design + 레이아웃을 SVG 로 그리는 DesignView·레이아웃 메모·`useFontDeps`(render.md R1·R5) · 의존: domain

## 백엔드 `app/src-tauri/src`
- ★`boot`(lib.rs) — 플러그인(단일 인스턴스 첫 번째)·setup·명령 등록·스모크 값 전달 · 의존: 전부
- ★`error` — AppError `{code,message,params}`·카탈로그 조회·`Lang`(ko·en, F14)(2026-12-15, 단계 5.5b) · 의존: 없음
- ★`redact` — 키 가림 순수 함수·비밀값 등록부 · 의존: 없음
- ★`logging` — tauri-plugin-log 설정·한 줄 형식·세션 ID · 의존: redact
- ★`platform` — OS 차이(치명 대화상자 → 자격 증명·프로세스 트리·알려진 폴더) · 의존: error
- ★`storage` — 데이터 폴더 배치·생성·원자적 쓰기·meta.json · 의존: error, platform
- ★`update` — 업데이트 확인·설치·E_UPDATE_VERIFY 매핑 · 의존: error
- ★`smoke` — 스모크 모드 설정·표식 파일 · 의존: error
- `domain` = `crates/core`(패키지 popeditor-core) — 저장 형식 타입·검증·파일명 규칙·AI 와이어 정규화·수정 적용(edit_wire·apply_ops)·변경 요약(diff)·대화 기록(history)·마이그레이션(design-format.md) · 의존: serde(+dev ts-rs)
- `crates/render`(popeditor-render) — 텍스트 레이아웃·그리기 목록·그릴 항목(scene)·PNG/JPG 래스터·encode·PDF·출력 이미지 읽기·font_info·svg_clean, I/O 없음(render.md) · 의존: domain
- `notices` = `notices.rs`(boot 옆 파일) — 오픈 소스 고지 `resources/notices/THIRD-PARTY-NOTICES.txt` 를 `include_bytes!` 로 묶어 크기·UTF-8 검사 뒤 명령 `app_notices` 로 돌려줌(F27, limits `noticesMaxBytes`) · 의존: error, domain(limits)
- `settings` — settings.json(formatVersion 2)·models-cache.json·`settings_*` 명령(F2·F9·F12·F13; 파일: store·migrate·general·commands·conn_commands·general_commands·model_commands·model_cache·login_session·login_commands·usage_commands·usage_prefs) · 의존: storage, ai, platform(open_url), domain
- `ai` — 연결 7종 표(conn)·고정 모델 카탈로그·조회 모델 등록부(fetched)·Provider trait·claude/codex/agy·CLI 실행(exec)·상태(status·overview)·키 정책(keys)·링크 허용 목록(links)(F2·F5~F7·F12) · 의존: platform, redact, error, domain(limits)
  - `ai/http` — HTTPS 직접 호출: client·sse·방언 4종(anthropic·openai·gemini·openrouter)·모델 목록·이미지 조각·사용량 조회 전송·OpenRouter 키 교환 전송(F12)·깃허브 SKILL.md 받기 `skill_fetch`(F15, `ai::skill_source` 로 skills 에 공개, `api.github.com` 정확한 주소 예외) · 의존: ai(conn·run), render(image_fit), redact, error (reqwest·rustls·tokio·base64)
  - `ai/auth` — CLI 로그인·로그아웃·OpenRouter 로그인(F12) · `ai/usage` — 사용량 조회·캐시(F13) (안내 파일은 각 폴더의 CLAUDE.md)
- `fonts` — 폰트 목록·업로드·폰트 바이트 메모리 캐시(F11) · 의존: storage, domain, render(font_info)
- `presets` — 프리셋 CRUD·로고(F3) · 의존: storage, domain, render(svg_clean)
- `templates` — 기본 10종·내 템플릿(F4) · 의존: storage, domain
- `assets` — 첨부 importer·tmp(F5), SVG 정리는 render::svg_clean 호출 · 의존: storage, domain, render, platform, redact(2026-12-15, 단계 5.5b)
- `skills` — 스킬 저장(`skills/<이름>/SKILL.md`)·가져오기(폴더·zip·붙여넣기·깃허브 링크)·내보내기·기본 4종·요청에 넣을 스킬 고르기(F15, 단계 5.6, 메인 결정 2026-12-15) · 의존: storage, settings(`skill_prefs` 만), ai(`skill_source` 만), error, domain(`popeditor_core::limits`), zip, tauri-plugin-dialog(Rust 쪽만, export 도 같은 크레이트로 폴더 선택)
  - 새 의존 크레이트: `zip`(default-features 끄고 deflate 읽기만, 내보내기는 Stored) · `tauri-plugin-dialog` 2.8.x 고정(MSRV 1.92 유지, `s56-precheck.md` §4) — Rust 쪽 `blocking_*` 만 쓰고 capabilities 는 바꾸지 않는다(JS 는 대화상자를 못 부름). 깃허브 받기는 `ai/http/skill_fetch.rs`(`ai` 쪽 수정, connect.md V-1)
- `jobs` — AI 작업 조율(생성 generate·수정 edit·공용 attempts)·진행·취소·재시도(F5·F6·F7) · 의존: ai(run·board·usage resume), settings(읽기), presets, templates, assets, skills(`for_request`), domain, logging(`job_scope`)(2026-12-15, 단계 5.5b)
- `projects` — 프로젝트 저장·열기·재적용(F10)·대화 기록·되돌리기(F7, history·edit) · 의존: storage, domain
- `export` — Exporter(PNG·JPG·PDF·.ai)·타일·파일 이름 묶음·출력 폴더·인쇄 그림(F9), 그리기는 render · 의존: fonts(layout_bundle), projects(read), settings(last_dir), storage, platform, render, domain, assets(TmpAssets::get), boot(DataDir) — 예외 사유 baseline D3
- (초안 추가) `storage` 에 자산 키 쓰기(put_asset, sha256)·`popasset://` 해석, `boot` 가 스킴 등록 — design-format.md F4
- (단계 4) `storage` 에 tmp 비우기·자산 복사(`tmp.rs`)·공용 ID(`id.rs`, presets 에서 옮김) — nav-drafts/s4-structure.md
