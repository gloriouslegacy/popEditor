# 단계 7 구조안 — 실사용자 가이드(F16) · release.yml · v0.1.0

상태: 초안(2026-12-16, architect) · 근거: 명세 F16(`docs/spec/guide.md`) · 로드맵 7행 · `docs/design/release.md` R1~R10 · `docs/nav-drafts/linux-release.md` L5~L8·N6~N8 · `docs/nav-drafts/s6-review.md` §5 · `docs/guides/run-policy.md`
표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`

## 결정 (2026-12-16 사용자 확정 — 아래 본문의 권장안과 다르면 이 줄이 우선)
- U1 공개: release.yml 이 스모크 통과 뒤 **바로 공개**(초안에서 멈추지 않음). 그래서 태그(★C5) 전에 가이드·노트·버전 확인을 끝낸다
- U2 문제 처리: CI·실측에서 나온 문제는 **전부 고친 뒤** 출시
- U3 Windows 실측: **사용자 수동 실측 없음** — Windows 는 CI 자동 시험·스모크만. s7-real-check.md 의 Windows 절과 C2 의 Windows 부분은 하지 않음(알려진 제한으로 노트에 적음)
- U4 CI 예산: 전체 실행만 1회로 셈, 실패 job 다시 돌리기는 안 셈, 3회째가 필요하면 묻는다
- U5 예시 사진: 스크립트로 그린 단순 그림
- U6 로컬 `tauri build`: 배포하지 않는 Linux AppImage 스모크용으로 허용(서명·업로드 없음, 산출물 커밋 안 함)
- U7 updater: 로그 flush 만 v0.1.0, `requireSignedVersion` 은 다음 릴리스
- 사용자 요청: 릴리스에 들어갈 실사용자 가이드는 완성되면 태그 전에 사용자에게 먼저 보여 준다(★사용자 확인 지점)
- P1 결과: 이 PC 에서 앱 크레이트 Windows 교차 clippy 는 도구(llvm-rc·MSVC 용 C 컴파일러) 없음으로 불가, core·render 는 통과 → 로컬 도구 설치 없이 CI 첫 실행에서 확인(사용자 확정). P2 없음
- 2026-12-16 사용자 확정: 태그 보호 없음(v* ruleset 만들지 않음) · v0.1.0 태그는 사용자 가이드 확인 뒤 사용자가 '태그' 라고 할 때(CI 4회차 49739751381 Windows·Linux 통과, 버전 0.1.0 241a81f, 태그 전 로컬 guide:browser 356건 통과)
- 메인 결정: M1 줄바꿈 JS 근사 · M2 그림 WebP · M3 캡처 이미지는 생성물이라 수정 파일 5개 셈에서 뺌 · M4(2026-12-16, A6b 검토 중간 1건): T16.7 은 release.yml 이 푼 zip 에 정적 검사(`check.mjs --dir`)와 CLAUDE.md 빠짐 단정만 하고, 브라우저 판정(file 열기·외부 요청 0)은 태그 전 로컬 `guide:browser`(대상 `docs/guide`)로 갈음 — zip 은 `docs/guide` 에서 CLAUDE.md 만 뺀 복사본이고, CI 에 Chrome 단계를 더하면 릴리스 실패 경로가 늘어서
- F16 추가(2026-12-16 사용자 확정, 명세 guide.md T16.9·T16.10): ② 설정 절 AI CLI 프롬프트(CLI 마다 1개·OS 고르기·구독 계정 로그인까지·복사 버튼) · 카페 예시 "화면 클릭 따라하기" 시뮬레이터. 발주 표 변경(메인 결정): A4 에 `cdp.mjs`·`shots.mjs` 분리(capture.mjs 329줄) + WebP + `guide:shots` + e1~e6 누를 곳 위치를 같은 순간에 재어 `docs/guide/img/<lang>/targets.js` 생성(영역 화면 안·중심점 요소 일치 검사, 생성물은 파일 수 셈 제외) · A5 에 en 위치 파일 · A6 을 A6a(정적 검사 T16.1·2·5·8·9 존재·설치 명령 꼴)와 A6b(브라우저 조작 검사 T16.3·7·9 복사·스크립트 끔·10, cdp.mjs 재사용)로 나눔 · 새 행 G1(impl, A6b 뒤): `docs/guide/guide.js`(복사·시뮬레이터, 모듈 아닌 스크립트)·시뮬레이터 CSS, 표본 페이지로 T16.9·T16.10 통과, reviewer 검토 · D1·D2 에 프롬프트 상자·시뮬레이터 마크업, 선행 G1 · release.yml publish 에 zip 검사(T16.7) 단계는 A6b 뒤 · A7 커밋 대상에 targets.js · 사용자 확인(★)에 시뮬레이터 따라가기·프롬프트 1개 실제 AI 에 붙여 보기

## 0. 결론 (메인이 읽을 칸)
- **캡처**: 개발 PC 의 헤드리스 Chrome + Vite 로 실제 화면 코드(`app/src`)를 띄우고, 가이드 전용 Vite 설정의 `resolve.alias` 로 `@tauri-apps/api/core`·`@tauri-apps/plugin-log` 두 모듈만 가짜로 바꾼다. 운영 코드 diff 0, 새 npm 패키지 0(Node 22 내장 WebSocket 으로 CDP 직접). [제안]
- **릴리스**: release.yml = ① 태그·버전·노트 검사 → ② ci.yml 을 `workflow_call` 로 재사용(Windows·Linux 빌드·스모크·artifact) → ③ publish job 이 latest.json 을 직접 조립·가이드 zip·zip 검사 뒤 **초안 릴리스 한 번에 생성**. 공개는 사용자 승인 뒤 메인이 `gh release edit`. [제안]
- **가장 비싼 문제**: ci.yml 이 한 번도 돌지 않았다 [실측 `gh run list --workflow ci.yml` 결과 0건]. 6개 단계의 `cfg(windows)` 코드·첫 tauri build·첫 스모크가 CI #1 에 몰려 "1~2회" 예산을 넘기기 쉽다 → 로컬 Windows 대상 교차 clippy(P1)와 로컬 AppImage 빌드·스모크(B2)를 CI 앞에 둔다.
- §7 표 26줄 = 서브 발주 20건(조건부 P2·B6, C3 은 실측 결과만큼 n건) + 메인·사용자 지점 6개(C0·C1·C2·U·C5·C6). 순서: P(사전 확인) ∥ A(캡처 틀) → B(릴리스 준비) → C1 CI #1 → C2 사용자 실측 → C3 고침·재캡처 → D(가이드 HTML) → C5 태그·release.yml → C6 공개.

## 1. 지금 상태 [실측]
| 항목 | 값 |
|---|---|
| `.github/workflows/` | `ci.yml` 하나(workflow_dispatch 전용, job `windows` 만). release.yml 없음 |
| CI 실행 이력 | ci.yml 0회(Pages 배포만 있음) |
| `tauri.conf.json` | `bundle.targets: ["nsis"]`(AppImage 아직), `createUpdaterArtifacts: true`, 공개키 커밋됨 |
| 버전 | `Cargo.toml` 0.0.1 |
| `app/scripts/` | `smoke.ps1`·`fixtures/{update-feed.json, dummy-update.bin}`. **`smoke.sh` 없음**(N6 미완), 피드 고정본에 `linux-x86_64` 키 없음 |
| 가이드 | `docs/guide/` 없음. `docs/.nojekyll` 있음(Pages 원천 = main `/docs`) |
| 화면의 Tauri 의존 | `@tauri-apps/*` import 는 `src/ipc/{invoke,jobs,settings}.ts` 세 파일뿐(eslint D2 가 막음). 자산 URL 은 `navigator.userAgent` 에 `Windows` 가 있으면 `http://popasset.localhost/…` |
| 레이아웃 | 화면 그리기(`canvas/svg.ts`)는 `fonts_layout` 응답의 줄·run 의 `textRange`·x·baselineY 만 쓰고 `glyphs` 는 그리지 않는다 |
| 도구 | `/usr/bin/google-chrome`, node v22.22.1, rustup 타깃 `x86_64-pc-windows-msvc` 설치됨. playwright·puppeteer 없음 |
| 선례 | `docs/feedback/` 검증을 레포 밖 스크래치 스크립트(헤드리스 Chrome + CDP 직접, 의존 0)로 했다 |
| 오류 코드 | F16 ⑨ 의 10개 코드가 `messages.ko.json` 에 모두 있다 |

## 2. 가이드 산출물 배치 [제안]
```
docs/guide/                     GitHub Pages 공개 + zip 원천
  index.html                    한국어 한 페이지(목차 + ①~⑨ + 예시)
  en/index.html                 English 한 페이지(같은 절·같은 그림 수)
  guide.css                     두 언어 공용(반응형, 외부 글꼴 없음)
  img/ko/<번호>-<이름>.webp     한국어 화면 캡처(생성물, 손으로 고치지 않음)
  img/en/<번호>-<이름>.webp     English 화면 캡처(같은 파일 이름 집합)
app/scripts/guide/              캡처·검사(운영 번들에 안 들어감)
  vite.config.ts                가이드 전용 Vite 설정 — alias 2개, root, 포트 1430
  index.html · entry.ts         가짜 시계·언어 고르기 → `src/main.tsx` 불러오기
  fake/tauri.ts                 `invoke`·`Channel`·log 함수 가짜(alias 대상)
  fake/backend.ts               명령 이름 → 처리 함수 표(상태 있음), 모르는 명령은 throw
  fake/jobs.ts                  생성·수정·로그인 Channel 진행 이벤트
  fake/layout.ts                `fonts_layout` 근사(Chrome measureText, glyphs 빈 배열)
  fake/data.ko.ts · data.en.ts  가짜 프리셋·프로젝트·설정·대화·사용량(언어별)
  fixtures/                     카페 시안 3개(ko·en JSON)·사진 1장·로고 1장
  cdp.mjs                       Chrome 띄우기·CDP 보내기(의존 0, 선례 꼴)
  shots.mjs                     촬영 목록(번호·이름·절·이동 단계 — 두 언어 공용)
  capture.mjs                   `npm run guide:shots` — 두 언어 전부 찍기 + DOM 글자 검사 + 크기 검사
  check.mjs                     `npm run guide:check [--zip <파일>] [--names <docs/local 목록>]`
  pack.sh                       `pack.sh <버전> <출력 폴더>` → `popeditor-guide-<버전>.zip`
```
| 파일 | 무엇이 바뀔 때 수정되는가 |
|---|---|
| `docs/guide/index.html`·`en/index.html` | 가이드 설명 글·절 구성이 바뀔 때 |
| `docs/guide/guide.css` | 가이드 읽기 모양(폭·글자 크기)이 바뀔 때 |
| `docs/guide/img/**` | 화면이 바뀌어 다시 찍을 때(명령 1회, 생성물) |
| `vite.config.ts`·`index.html`·`entry.ts` | Tauri 모듈 경계·가짜 시계 값이 바뀔 때 |
| `fake/tauri.ts` | `@tauri-apps/api` 에서 ipc 가 쓰는 함수가 늘 때 |
| `fake/backend.ts` | 백엔드 명령이 늘거나 반환 모양이 바뀔 때(ipc 묶음 파일과 짝) |
| `fake/jobs.ts` | 생성·수정·로그인 진행 이벤트 모양이 바뀔 때 |
| `fake/layout.ts` | `TextLayout` 모양이 바뀔 때 |
| `fake/data.*.ts`·`fixtures/` | 가이드 예시 내용(카페 이름·문구)이 바뀔 때 |
| `cdp.mjs` | Chrome 실행 방식이 바뀔 때 |
| `shots.mjs` | 찍을 화면 목록·순서가 바뀔 때 |
| `capture.mjs` | 촬영 규칙(창 크기·형식·검사 항목)이 바뀔 때 |
| `check.mjs` | 완료 기준 T16.x 검사 방법이 바뀔 때 |
| `pack.sh` | zip 이름·안쪽 폴더 꼴이 바뀔 때 |

규칙 [제안]
- 언어 링크·이미지·CSS 는 상대 경로로, 폴더가 아니라 **`index.html` 을 명시**한다(`en/` 처럼 폴더로 걸면 zip 을 풀어 파일로 열 때 깨짐 — T16.7).
- 그림 형식 WebP(Chrome `Page.captureScreenshot` 의 `format: "webp"`, 품질 고정) — PNG 1280×800 에 시안 사진이 들어가면 300KB 를 넘기 쉽다 [추정]. 질문 M2.
- `<img>` 에 `width`·`height`(1280·800)와 `loading="lazy"`, CSS `img{max-width:100%;height:auto}`. 표는 `overflow-x:auto` 상자 안(T16.3 은 문서 scrollWidth 만 셈).
- `app/tsconfig.json` 의 `include` 에 `scripts/guide` 를 더해 가짜 백엔드가 `src/ipc` 의 DTO 타입을 import 하게 한다 → ipc 모양이 바뀌면 `npm run typecheck` 가 가짜를 깨뜨려 알린다(위험 3 대책).
- 검사 스크립트는 `*.test.*` 이름을 쓰지 않는다(`npm test` 범위 밖). `console` 대신 `process.stdout.write`(eslint `no-console`).
- `structure.md` 의 `app/scripts` 줄과 `app/CLAUDE.md` 공개 진입점에 `scripts/guide/`·`npm run guide:shots|guide:check` 를 더한다(메인 작성).

## 3. 앱 화면 자동 캡처 방법 (F16 가정 "캡처 틀은 새로" 의 구체안)

### 결정 [제안]: 웹 빌드(Vite dev) + 가짜 ipc(alias) + 헤드리스 Chrome(CDP 직접)
1. `vite --config scripts/guide/vite.config.ts`(포트 1430, 기존 1420 과 겹치지 않음). alias: `@tauri-apps/api/core` → `fake/tauri.ts`, `@tauri-apps/plugin-log` → `fake/tauri.ts`. `src/` 는 한 줄도 바뀌지 않는다.
2. `entry.ts` 가 `?lang=ko|en&shot=<이름>` 을 읽어 가짜 상태를 고르고, `Date`(인자 없는 생성·`Date.now`)를 고정 기준값 + `performance.now()` 경과로 바꾼 뒤 `src/main.tsx` 를 불러온다 → "방금"·날짜·초기화 남은 시간이 매번 같다.
3. `cdp.mjs` 가 Chrome 을 `--headless=new --hide-scrollbars --force-device-scale-factor=1` 로 띄우고 창 1280×800, `Emulation.setUserAgentOverride` 에 `Windows` 를 넣어 자산 주소를 `http://popasset.localhost/…` 로 만든다. `Fetch.enable`(그 호스트만)로 가로채 `fixtures/`·`app/src-tauri/resources/fonts/`·`resources/templates/builtin.json` 바이트를 돌려준다(읽기만).
4. `shots.mjs` 의 각 장: 시작 화면·가짜 상태로 열기 → 단계(누르기·입력·파일 첨부 `DOM.setFileInputFiles`)는 **문구 키**로 가리킨다(`messages.<lang>.json` 에서 글자를 찾음 — 두 언어 같은 단계). 대기 → 찍기.
5. 매 장 판정(실패하면 즉시 종료 코드 1): 콘솔 오류 0 · `localhost`·`popasset.localhost` 밖 요청 0 · 가짜가 모르는 명령 0 · 화면에 `E_` 오류 표시가 없음(⑨ 오류 장은 기대 코드만) · DOM `innerText` 검사(en 장 한글 0 — 내장 견본·`한국어` 예외 / 키·이메일·개인 경로·설치 명령·명세 번호 0, T16.4·T16.5) · 파일 300KB 이하, 끝에 합 20MB 이하(T16.6).
6. `fonts_layout` 은 `fake/layout.ts` 가 Chrome `OffscreenCanvas.measureText` 로 단어 단위 줄바꿈 근사(한글 keep-all 흉내, `glyphs: []`). 그리기가 glyphs 를 안 쓰므로 충분 [실측 canvas/svg.ts:49~53]. 실제 앱과 줄바꿈 위치가 한두 글자 다를 수 있음 — 질문 M1.

### 대안
| 안 | 얻는 것 | 포기하는 것 | 판정 |
|---|---|---|---|
| **A. Vite + alias 가짜 + CDP 직접** | 운영 코드 0·새 패키지 0·CI 러너에서도 node 만으로 검사 가능. 선례(`docs/feedback`) 꼴 | CDP 대기·클릭 도우미를 직접(약 100줄), 레이아웃 근사 | 권장 |
| B. A + `playwright-core` devDependency(시스템 Chrome 사용, 브라우저 내려받기 없음) | 자동 대기·선택자 안정, 코드 짧음 | 새 패키지(라이선스 Apache-2.0 [추정 — 설치 전 `npm view playwright-core license` 확인]), 잠금 파일 커짐, CI publish job 에 `npm ci` 필요 | A 의 스파이크(A1)가 대기 문제로 막히면 |
| C. `@tauri-apps/api/mocks`(`mockIPC`) 로 `__TAURI_INTERNALS__` 주입 | 이미 있는 의존 | Channel 메시지 순번 형식이 내부 구현이라 판마다 깨질 수 있음 [추정] | 기각 |
| D. 실제 앱(tauri dev) + WebDriver(WebKitGTK) + 가짜 데이터 폴더 | 진짜 백엔드·진짜 줄바꿈 | 생성·수정은 실제 AI 라 매번 다름(F16 "고정값" 위반), 드라이버 맞추기, 화면이 WebKitGTK(Windows 사용자 화면과 다름) | 기각 |
| E. 레이아웃만 Rust 로 미리 기록(`#[ignore]` 시험이 `fixtures/layout.*.json` 출력) | 실제와 같은 줄바꿈 | `app/scripts/guide/` 밖(src-tauri 시험)에 파일, 문구 바꿀 때마다 Rust 재실행 | 질문 M1 의 (b) |

## 4. 카페 봄 신메뉴 포스터 예시 흐름 [제안]
가짜 데이터(ko / en): 가게 `봄볕 카페` / `Sunny Spring Café`, 신메뉴 `딸기 라떼 5,500원` / `Strawberry Latte $4.50`, 크기 A3 세로. 사진·로고는 `fixtures/` 의 스크립트로 그린 그림(질문 U5). 모든 키는 가짜(`…ab12`), 사람 이름·이메일 없음.

| 장 | 이름 | 화면 상태 | 쓰이는 절 |
|---|---|---|---|
| 01 | home | 첫 실행 홈(프로젝트 없음) | ① |
| 02 | settings-ai | 설정 AI 연결 — 구독 로그인 카드·API 키·OpenRouter 무료 | ② |
| 03 | settings-key | API 키 등록 펼침(끝 4자리 표시) | ② |
| 04 | settings-general | 화면 언어·테마 | ② |
| 05 | preset-list | 프리셋 목록 | ③ |
| e1 | preset-cafe | 카페 프리셋 — 브랜드 색 2개·글꼴·로고 | ③·예시 1 |
| e2 | attach-photo | 생성 화면 — 프롬프트 "봄 신메뉴 딸기 라떼 포스터"·사진 첨부·시안 3·연결 칩 | ④·예시 2 |
| e3 | candidates | 시안 3개 카드(가짜 진행 끝) | ④·예시 3 |
| e4 | pick | 하나 고른 직후 편집기 | 예시 4 |
| e5 | chat | 대화로 수정 — "제목을 더 크게, 가격을 아래에" → 바뀐 요소 표시 | ⑤·예시 5 |
| e6 | edit | 직접 편집 — 텍스트 선택·속성 패널 | ⑥·예시 6 |
| e7 | export | 출력 화면 — PNG·PDF·DPI | ⑦·예시 7 |
| 06 | projects | 프로젝트 목록(카페 포함 3개) | ⑧ |
| 07 | templates | 내 템플릿 | ⑧ |
| 08 | skills | 스킬 목록(기본 4종) | ⑧ |
| 09 | error | 생성 실패 카드 — `E_LOGIN` 문구 예 | ⑨ |
예시 절 끝에 "실제 AI 결과는 매번 다릅니다" 한 줄(T16.8). OS 가 그리는 단계(설치 화면·SmartScreen·AppImage 실행 권한·브라우저 로그인 창·파일 대화상자)는 글만. 언어당 16장 [추정 크기 장당 60~150KB, 합 5MB 안].

## 5. 릴리스 — release.yml · ci.yml 변경점 · CI 계획

### 5-1. ci.yml 변경(N7) [제안]
- `on:` 에 `workflow_call:` 추가(`workflow_dispatch` 유지, 자동 트리거 없음 — `.github/CLAUDE.md` 규칙 그대로).
- 새 job `linux`(`ubuntu-24.04`, `windows` 와 나란히 — 서로 `needs` 없음): apt(release.md R7 목록) → setup-node·rust → `npm ci` → `npm run tauri build -- --bundles appimage`(서명 env 는 Windows 와 같은 조건부 꼴) → AppDir 에 `im-ibus.so`·fcitx5 모듈 있는지 검사(R10) → `smoke.sh <AppImage>` → artifact `popEditor-linux-<sha>`(AppImage + `.sig`). 검사(fmt·clippy·test)는 하지 않는다(개발 PC 가 같은 OS).
- `windows` artifact 이름 `popEditor-<sha>` → `popEditor-windows-<sha>`(계약 아님).
- `tauri.conf.json` `bundle.targets: ["nsis", "appimage"]`(L5).

### 5-2. release.yml(N8) — 권장안 [제안]
트리거 `push: tags: v*`. 최상위 `permissions: contents: read`.
| job | 러너 | 하는 일 | 실패하면 |
|---|---|---|---|
| `verify` | ubuntu-24.04 | 태그 = `v`+Cargo 버전(R7-1) · `docs/release-notes/v<버전>.md` 있음 · `node app/scripts/guide/check.mjs`(HTML 정적 검사, 의존 0) | 아무것도 안 만듦 |
| `build` | (재사용) | `uses: ./.github/workflows/ci.yml`, `secrets: inherit` → Windows 검사·NSIS·스모크, Linux AppImage·스모크, artifact 2개 | 아무것도 안 만듦 |
| `publish` | ubuntu-24.04, `permissions: contents: write`, `needs: [verify, build]` | artifact 2개 내려받기 → `node app/scripts/latest-json.mjs`(두 `.sig` 를 읽어 `windows-x86_64`·`linux-x86_64` 두 키, url = `releases/download/<태그>/<파일>`) → 두 키 검사 → `pack.sh` 로 가이드 zip → `check.mjs --zip`(풀어서 file:// 로 열기, 외부 요청 0, T16.7 — 러너의 Chrome [추정 ubuntu-24.04 이미지에 있음]) → `gh release create <태그> --draft --title "popEditor <태그>" --notes-file …` 에 설치 파일·AppImage·두 `.sig`·`latest.json`·가이드 zip 을 한 번에 | 초안도 안 생김 |
- 공개(`gh release edit <태그> --draft=false --latest`)는 워크플로 밖에서 사용자 승인 뒤 메인이 실행(질문 U1).
- 릴리스 노트 원천 `docs/release-notes/v0.1.0.md`(documenter): 설치 안내 한 줄씩(Windows SmartScreen "추가 정보 → 실행", AppImage 실행 권한·"홈 폴더에 두세요"·Ubuntu 24.04 이상), **가이드 zip·웹 주소 한 줄**(T16.8), 알려진 제한(실측 못 한 항목).
- 새로 처음 도는 부분은 `verify`·`publish` 뿐이고, 둘 다 로컬에서 같은 명령으로 미리 돌릴 수 있다(`gh release create` 만 제외).

대안
| 안 | 얻는 것 | 포기하는 것 | 판정 |
|---|---|---|---|
| **R-A 위 표(ci.yml 재사용 + latest.json 직접 조립 + 마지막에 초안 한 번)** | 빌드 단계는 CI #1 에서 이미 검증된 같은 파일, 반쯤 만든 초안이 안 생김, tauri-action 의 합치기 동작에 기대지 않음 | `latest-json.mjs`(약 60줄)를 우리가 유지, AppImage 서명 대상 파일 이름을 첫 빌드에서 확인 | 권장 |
| R-B release.md R7 원안(OS job 마다 `tauri-action` `releaseDraft`·`includeUpdaterJson`) | 스크립트 적음, 흔한 꼴 | 두 job 의 latest.json 합치기 [추정], 첫 job 만 성공하면 반쪽 초안, 빌드 단계가 ci.yml 과 두 벌 | 기각(R7 원안의 "[추정]" 이 그대로 위험) |
| R-C 단일 job(Windows)만 + Linux 는 다음 릴리스 | 가장 단순 | 2026-12-09 사용자 확정(v0.1.0 에 AppImage 포함) 위반 | 기각 |

### 5-3. CI 수동 실행 계획 (예산 1~2회)
| 회차 | 무엇 | 선행 | 사용자 승인 |
|---|---|---|---|
| CI #1 | `gh workflow run ci.yml --ref main`(Windows·Linux job) → artifact 로 사용자 실측 | P1 통과(또는 P2 반영) · B1(피드 고정본 main 푸시) · B2 로컬 AppImage 스모크 통과 · secret 2개 등록 확인 | ★ 실행 승인 |
| 릴리스 #2 | `v0.1.0` 태그 푸시 → release.yml → 초안 | C2 실측 · C3 고침 · B7 버전 · D 가이드 · 로컬 `check.mjs`·`latest-json.mjs` 통과 | ★ 태그 승인 · ★ 공개 승인 |
- CI #1 이 실패하면 고친 뒤 다시 돌리는 것이 2회째가 되고 릴리스는 3회째 → 그때 사용자에게 예산 초과를 묻는다(U4).
- 실패 job 하나만 다시 돌리기(`gh run rerun --failed`, AppImage 도구 내려받기 실패 등 R10)는 회차로 세지 않는 것을 권장(U4).

## 6. 실측 목록 — 누가 하는가
Windows 는 **사용자 수동**(CI #1 artifact 설치본, Windows PC — U3), Linux AppImage 는 사용자 수동(개발 PC). 결과 기록 양식은 `docs/guides/s7-real-check.md`(B5, documenter)로 낸다. ●= 배포 전 필수(결과에 따라 코드가 바뀔 수 있음), ○ = 결과만 기록(안 되면 알려진 제한).
| # | 항목 | 출처 | 필수 |
|---|---|---|---|
| W1 | 설치 파일 실행·SmartScreen 경고 문구·시작 메뉴·첫 실행 홈·단일 인스턴스 | release.md 결과 ⑤ | ● |
| W2 | 데이터 폴더 실패 대화상자 모양(E_DATA_DIR)·치명 대화상자 OS 언어 | release.md ⑤ · F14 상태 | ○ |
| W3 | API 키 저장 → 재시작 → 끝 4자리 표시·삭제(자격 증명 관리자 왕복) | F2 상태 | ● |
| W4 | claude: 로그인 버튼·키 방식 `auth status`·생성 3안 시간(60초 재측정)·수정 1회·`--effort` | F2·F4·F5 상태 · ai-cli.md | ● |
| W5 | codex: 로그인 출력·로그인 뒤 안 끝나는지·파이프 stdin 코드·이미지 입력·3안 시간·사용량 칸 | connect.md [모름] 표 · F13 | ● |
| W6 | agy(공식 설치): 로그인 상태 `login --status` 종료 0 · 로그아웃 상태 `usage`·생성 `-p` 가 브라우저를 여는지 · `--no-browser` 로그인 · 사용량 칸 | 로드맵 7 줄 6 · connect.md "배포 전 필수" | ● |
| W7 | 생성 취소 시 프로세스 트리 종료(작업 관리자에 CLI 남지 않음)·`.cmd` 셰임 인자 | F6 상태 · ai-cli.md | ● |
| W8 | 출력: 인쇄 창·`@media print` 한 장·실제 크기 배율(자로 mm) | s6-review §5 · F9 상태 | ○(다르면 s6-review Q3 (a)) |
| W9 | 출력: 긴 이름으로 260 경로 한도 판정·OneDrive 로 옮긴 문서 폴더 기본값·폴더 열기·폴더 대화상자(부모 창·시작 폴더) | s6-review §5 | ○ |
| W10 | 16384² PNG·JPG 내보내기 시간·메모리(작업 관리자) | s6-review §5 | ○ |
| W11 | English 최소 창 1024×700 잘림 없음 · 영어 요청 생성·수정 1회 | F14 상태 | ○ |
| W12 | 업데이트 확인 실패 표시(오프라인) | F1 T1.3 수동 대응 | ○ |
| L1 | AppImage 실행(실행 권한 부여 뒤)·빈 화면 여부 | linux-release L7 | ● |
| L2 | 한글 조합 입력(ibus, Wayland·X11 중 쓰는 것) — T1.8 | L7 · F1 | ● |
| L3 | AppImage 에서 CLI 3종 상태·agy 로그아웃 `-p` 브라우저 여부 | 로드맵 7 · L7 | ● |
- 실사용 수동(○): 벡터 편집 프로그램에서 .ai 열어 편집 1회, 실제 프린터 1장(s6-real-check 남은 것과 같이).
- 자동으로 대신하는 것: T1.1~T1.5(두 OS 스모크)·T1.7(AppImage 경로 없음)·Windows `cargo test`(CI #1).
- 이 목록의 결과로 F2 판별 규칙·오류 문구가 바뀌면 가이드를 다시 찍는다(C3).

## 7. 발주 표
★ = 사용자 승인·수동 지점. 역할 표기: impl = implementer, doc = documenter.
| # | 역할 | 수정 파일(≤5) | 선행 | 완료 기준(1개) | T |
|---|---|---|---|---|---|
| P1 | runner | 없음 | — | `app/src-tauri` 에서 `cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings` 결과 보고(통과 / 오류 파일·줄 목록 / 빌드 스크립트 때문에 못 돎) | F1 CI 대비 |
| P2 | impl | P1 이 짚은 파일(5개 넘으면 나눔) | P1 실패 | 같은 명령 통과 + Linux 로컬 검사 6종 통과 | 〃 |
| P3 | runner | 없음 | — | 설치된 tauri-bundler 판의 AppImage 런타임이 libfuse2 를 요구하는지(소스·문서 읽기)와 ubuntu-24.04 러너·사용자 PC 대처 보고 | N7 선행 |
| A1 | impl | `scripts/guide/{vite.config.ts, index.html, fake/tauri.ts, fake/backend.ts, capture.mjs}` | — | 스파이크: ko 화면 3장(01 home·02 settings-ai·e6 edit 에 해당하는 빈 편집기) PNG/WebP 생성, 콘솔 오류 0·외부 요청 0, `git diff --stat app/src` 0 | T16.6 일부 |
| A2 | impl | `fake/backend.ts`, `fake/data.ko.ts`, `entry.ts`(가짜 시계), `app/tsconfig.json`(include) | A1 | §4 의 목록·설정·프리셋·프로젝트·템플릿·스킬·폰트·출력 명령이 가짜 표에 있고, 그 장들이 모르는 명령 0 으로 찍힘 + `npm run typecheck` 통과 | T16.6 |
| A3 | impl | `fake/jobs.ts`, `fake/layout.ts`, `fixtures/` 시안 ko JSON·사진·로고 | A2 | e2~e5 가 진행 이벤트(생성 3안·수정)로 찍히고 시안 글이 줄바꿈돼 보임 | T16.2 그림 |
| A4 | impl | `cdp.mjs`, `shots.mjs`, `capture.mjs`, `app/package.json`(`guide:shots`) | A3 | `npm run guide:shots -- --lang ko` 1회로 §4 ko 16장 + DOM 글자·크기 검사 통과, 두 번 돌려 같은 결과 | T16.5·T16.6 |
| A5 | impl | `fake/data.en.ts`, `fixtures/` 시안 en JSON | A4 | `npm run guide:shots` 1회로 ko·en 32장, en 장 DOM 한글 0(예외 제외) | T16.4·T16.6 |
| A6 | impl | `check.mjs`, `pack.sh`, `app/package.json`(`guide:check`) | A4 | 스크래치의 작은 표본 HTML 로 T16.1·2·3·5·6·7·8 검사가 각각 통과·실패를 가름(일부러 깨뜨린 표본 1개씩) | T16.1~T16.8 검사기 |
| B1 | impl | `scripts/smoke.sh`, `scripts/fixtures/update-feed.json` | — | 로컬 release 바이너리로 `smoke.sh` 통과(T1.4 는 고정본 main 푸시 뒤 다시) — N6 | T1.1~T1.5·T1.7 |
| B2 | impl | `tauri.conf.json`, `.github/workflows/ci.yml` | B1, P3 | ★U6 허용 시: 로컬 `tauri build --bundles appimage`(버림 키 env) → AppImage 로 `smoke.sh` 통과 + `actionlint` 통과 — N7 | T1.x Linux |
| B3 | impl | `.github/workflows/release.yml`, `scripts/latest-json.mjs`, `scripts/latest-json.test.mjs` | B2, A6 | `actionlint` 통과 + `latest-json` 시험(가짜 sig 두 개 → 두 키·url 형식·버전, 하나 없으면 실패) — N8 | F1·T16.7 연결 |
| B4 | doc | `docs/design/release.md`(R1·R7 단계 표·R10), `docs/release-notes/v0.1.0.md`(새) | B3 | R7 표가 release.yml 과 같고(F16 요구), 노트에 가이드 zip·웹 주소 한 줄 | T16.8 노트 |
| B5 | doc | `docs/guides/s7-real-check.md`(새) | — | §6 W1~W12·L1~L3 을 사용자가 따라 할 단계·기대 결과·기록 칸으로 | — |
| B6 | impl | `src-tauri/src/update/*`(1~2개) | U7 | 조건부: install 직전 로그 flush(시험 1개) | F1 |
| C0 | 메인 | — | B1·B2 | 피드 고정본·ci.yml 을 main 에 푸시(run-policy "보고하고 계속") | T1.4 |
| C1 | ★메인 | — | C0, P1/P2, secret 확인 | ★사용자 승인 뒤 CI #1 실행, 두 job 통과·artifact 2개 | F1 |
| C2 | ★사용자 | — | C1 | §6 실측 결과를 `s7-real-check.md` 에 기록 | F2·F4~F6·F9·F13·F14 남은 것 |
| C3 | impl ×n | 실측이 짚은 파일 | C2 | 항목마다 1발주(U2 범위). 화면이 바뀌면 끝에 `npm run guide:shots` 재실행 | 각 F |
| A7 | impl | `docs/guide/img/**`(생성물 — 파일 수 셈 예외, M3) | C3, A5 | 최종 캡처 커밋, `guide:shots` 통과 | T16.6 |
| D1 | doc | `docs/guide/index.html`, `docs/guide/guide.css` | A7, A6 | ko 페이지가 `guide:check --lang ko` 통과(①~⑨·예시·이미지·alt·폭·금지 글자·오류 10종·"매번 다름") | T16.2·3·5·8 |
| D2 | doc | `docs/guide/en/index.html` | D1 | `guide:check` 전체 통과(두 언어 절 순서·그림 수 같음) + `--names docs/local/<목록>` 0 | T16.1·T16.4·T16.5 |
| ★U | 사용자 | — | D2 | 그림 안 글(썸네일·시안)·초보 관점 읽기 확인 1회 | T16.4 한계 |
| B7 | impl(medium) | `Cargo.toml`, `Cargo.lock` | ★U | 0.0.1 → 0.1.0, `cargo check` 통과 | R6 |
| C5 | ★메인 | — | B7, B3, B4 | ★사용자 태그 승인 → `v0.1.0` 푸시 → release.yml 통과, 초안에 파일 7개(설치 파일·AppImage·sig 2·latest.json·가이드 zip) | T16.7·F1 |
| C6 | ★메인 | — | C5 | ★사용자가 초안 확인·공개 승인 → `gh release edit v0.1.0 --draft=false --latest` → `releases/latest/download/latest.json` 응답에 두 키 | F1 |
- 병렬: P1·P3·A1·B1·B5 는 서로 독립. A 줄과 B 줄은 파일이 겹치지 않는다(`app/package.json` 은 A4 → A6 순차).
- 검토: A1~A6·B1~B3·B6·C3 은 reviewer. B1·B3(서명 env·`contents: write`·토큰)는 security-reviewer 대상 [제안 — 조건은 ref §3-5 로 메인 판단]. D1·D2·B4·B5 는 메인 diff 검수.
- 안내 파일(메인 작성): `app/CLAUDE.md`(scripts/guide·npm 명령·smoke.sh), `.github/CLAUDE.md`(linux job·workflow_call·release.yml 실제 단계·공개는 수동), `structure.md` 줄. B3 뒤 한 번에.

## 8. 질문 (결과물이 달라지는 것만)
| # | 대상 | 질문 | 권장 | 선택지 |
|---|---|---|---|---|
| U1 | 사용자 | 초안 → 공개를 누가 하나 | (a) | (a) 워크플로는 초안까지, 사용자 승인 뒤 메인이 `gh release edit` 로 공개(run-policy "릴리스·배포 매번 물어봄"과 같음) · (b) 워크플로가 검사 뒤 자동 공개(R7 원안) · (c) GitHub Environment 필수 승인자로 같은 실행 안에서 승인(레포 설정 1회 필요) |
| U2 | 사용자 | Windows 실측에서 문제가 나오면 v0.1.0 범위 | (a) | (a) ● 항목(설치·키·생성·CLI 판별·취소)만 고치고 ○ 항목은 릴리스 노트 '알려진 제한' + v0.1.1 · (b) 전부 고친 뒤 릴리스 · (c) 고치지 않고 알려진 제한으로만 |
| U3 | 사용자 | Windows 실측 수단 | (a) | (a) 사용자 Windows PC 에서 CI artifact 설치본으로 · (b) 가상 머신(Windows 평가판) · (c) Windows PC 없음 — CI 자동 항목만, 나머지는 알려진 제한으로 공개 |
| U4 | 사용자 | CI 예산 세는 법 | (a) | (a) 실행 1회 = 워크플로 실행 1회, 실패 job 만 다시 돌리기는 세지 않음, 3회째가 필요하면 그때 묻기 · (b) 다시 돌리기도 1회로 셈 · (c) 이번 단계는 상한 없이 통과까지 |
| U5 | 사용자 | 예시 사진·로고 소재 | (a) | (a) 스크립트로 그린 단순 그림(권리 문제 0, 다시 찍어도 같음) · (b) 사용자가 권리를 가진 음료 사진 1장(300KB 이하로 줄여 커밋) · (c) 무료 사진 사이트 사진(출처 기록 필요) |
| U6 | 사용자 | 로컬 `tauri build`(AppImage 스모크용, 배포 안 함) 허용 | (a) | (a) 허용 — CI 전에 B2 에서 1~2회, 배포는 러너 빌드만 · (b) 금지 — AppImage 는 CI #1 에서 처음 만듦(실패 시 예산 소모) |
| U7 | 사용자 | updater 보강(로드맵 7 줄 7) | (a) | (a) 로그 flush 만 v0.1.0 에(B6), `requireSignedVersion` 은 다음 릴리스 — 서명에 버전이 들어가는지 [모름]이라 켜면 업데이트가 막힐 수 있고 v0.1.0 바이너리에 굳음 · (b) 둘 다 다음 릴리스 · (c) 둘 다 v0.1.0(서명 버전 확인 발주 1건 추가) |
| M1 | 메인 | 가이드 그림의 줄바꿈 | (a) | (a) JS 근사(`fake/layout.ts`) — 실제와 한두 글자 다를 수 있음 · (b) Rust 로 미리 기록(대안 E, `src-tauri` 시험 파일 추가 — F16 위치 조건 밖이라 사용자 확인 필요) |
| M2 | 메인 | 그림 형식 | (a) | (a) WebP 고정 품질(크기 안전) · (b) PNG(300KB 넘는 장이 나오면 실패) |
| M3 | 메인 | A7 생성물 파일 수 | (a) | (a) `docs/guide/img/**` 는 생성물이라 '수정 파일 5개' 셈에서 뺌(ts-rs gen 과 같은 취급) · (b) 언어·절별로 나눠 여러 발주 |

## 9. 가장 비싼 위험 3개
1. **CI 첫 실행에 처음인 것이 몰림** [실측: ci.yml 실행 0회] — Windows 의 `cfg(windows)` 코드 첫 컴파일·clippy `-D warnings`·Windows `cargo test`·첫 서명 빌드·첫 NSIS 스모크·첫 AppImage(+libfuse2 [모름]·IME 모듈)가 CI #1 하나에 있다. 하나만 깨져도 예산 2회 중 1회를 쓴다. 대책: P1(교차 clippy, 링크는 안 함), B2(로컬 AppImage + smoke.sh), B3 의 로컬 시험, 실패 job 만 다시 돌리기(U4).
2. **공개는 되돌리기 어렵다** — v0.1.0 이 공개되면 식별자·updater 엔드포인트·공개키·스모크 표식 계약·`latest.json` 형식이 설치본에 굳는다. 잘못된 url·한 OS 키 누락이 공개되면 이미 설치한 사용자는 다음 릴리스로만 고칠 수 있다(사후 대처는 `--prerelease` 로 latest 되돌리기, R9). 대책: publish job 의 두 키·url 검사, 초안 상태에서 사용자 확인(U1 (a)), C6 뒤 `latest.json` 실제 응답 확인.
3. **가짜 백엔드와 실제 화면이 어긋남** — 실측 뒤 F2 판별·문구가 바뀌거나 ipc DTO 가 바뀌면 가짜가 낡아 그림이 틀린 상태를 조용히 보여줄 수 있다. 대책: 가짜를 `src/ipc` 타입으로 묶어 `typecheck` 가 깨지게(A2), 모르는 명령·콘솔 오류·`E_` 표시가 있으면 촬영 실패(A1·A4), 최종 촬영 A7 을 실측 고침(C3) 뒤로.

## 10. 손대지 않아도 되는 것
- `app/src/**`·`app/src-tauri/src/**` 운영 코드(B6·C3 제외) — 캡처는 alias 로 바깥에서 바꾼다.
- `smoke.ps1`·스모크 환경변수·표식 계약(R8), 식별자·공개키·서명 키(R2·R4), `windows*.rs`.
- `docs/feedback/`(목업 피드백 페이지, 가이드와 별개 — CSS 꼴만 참고).
- ci.yml 의 Windows 단계 순서·`windows-2022` 고정·secret 이름.
- s6-review 부채(raster·pdf·run 350 가득 등) — 단계 7 은 그 파일들을 늘리지 않는다(C3 가 건드리면 그때 선분할).

## 11. 확인 못 한 것
- 헤드리스 Chrome 에서 앱이 실제로 뜨는지(StrictMode 두 번 호출·`Channel` 가짜 동작)·CDP `Fetch` 로 `popasset.localhost` 가로채기 [추정] — A1 스파이크가 확인.
- ubuntu-24.04 러너의 Chrome 유무·libfuse2 [모름], tauri-action·bundler 의 AppImage 서명 파일 이름 [추정].
- 교차 clippy 가 Linux 에서 끝까지 도는지 [모름 — f2-ai-structure 에서도 미확인].
- secret 2개 실제 등록 여부(`.github/CLAUDE.md` 는 "등록됨") [모름 — Actions 설정은 보지 않음].
- `docs/spec/popeditor.md` 는 grep 으로 '단계 7' 줄만, connect.md·ai-cli.md 는 해당 줄만 봤다.
