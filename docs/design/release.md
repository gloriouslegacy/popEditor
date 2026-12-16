# release 배치·번들·업데이트·CI·스모크
상태: 확정      날짜: 2026-12-04

## 조건

- F1(설치·실행·단일 인스턴스·데이터 폴더·업데이트 확인/알림/검증), C9(Windows·Linux, 개발은 Linux, 확인은 Actions Windows·Ubuntu 러너), C11(Windows 설치 파일 + Linux AppImage + 자동 업데이트, 코드 서명 없음).
- 사용자 확정(2026-12-09): v0.1.0 에 Windows 설치 파일 + Linux AppImage 함께, Mac 은 지금 배포하지 않고 가능성만. 지원 하한 Ubuntu 24.04 이상. 구조안 `docs/nav-drafts/linux-release.md`(L1~L8) — 아래 Linux 줄은 그 안을 따르며 단계 7 직전 도입분이다.
- 사용자 확정(2026-12-04): 첫 태그·릴리스는 **1단계(F1~F11) 완료 때 v0.1.0**. 그 전에는 PR/푸시마다 검사 + Windows 설치 파일 빌드·무인 설치 스모크 → **artifact 로만 보관(태그·릴리스 없음)**. 이전→새 버전 업데이트 실측은 v0.1.0 **다음 릴리스**에서. 저장소 public(gloriouslegacy/popEditor). 업데이트 피드 = 이 저장소 GitHub Releases 최신.
- 사용자 요구: CI·릴리스를 1~2회 시도 안에 끝냄 → 첫 실행 실패 요인을 미리 줄인다.

## 결정

### R1 폴더 배치 — 지금 도입
레포 루트에 새로 생기는 것은 `app/`, `.github/`, `.gitignore` 3개뿐(문서·목업은 기존 `docs/`·`prototype/`).
```
.github/workflows/ci.yml        PR·push 검사 + Windows 빌드·스모크·artifact
.github/workflows/release.yml   도입 조건: 마지막 단계(v0.1.0)
app/  package.json · package-lock.json · vite.config.ts · tsconfig.json · eslint.config.js · index.html
app/shared/messages.ko.json     오류·안내 문구 단일 원천(baseline D6)
app/scripts/smoke.ps1           Windows 스모크(CI·릴리스 공용)
app/scripts/smoke.sh            Linux 스모크(bash + jq, CI·릴리스 공용, L8)
app/scripts/fixtures/           스모크용 업데이트 피드 고정본(R8)
app/src/                        React(shell·features·ipc·ui·domain)
app/src-tauri/  Cargo.toml([workspace]) · Cargo.lock · build.rs · tauri.conf.json · capabilities/default.json · icons/ · src/
```

### R2 앱 식별자·이름·데이터 폴더 — 지금 도입, **되돌리기 어려움**
- `identifier` = `io.github.gloriouslegacy.popeditor` → 데이터 폴더 `%APPDATA%\io.github.gloriouslegacy.popeditor\`, 로그 `%LOCALAPPDATA%\io.github.gloriouslegacy.popeditor\logs\`.
- Linux: 데이터 `$XDG_DATA_HOME/io.github.gloriouslegacy.popeditor`(보통 `~/.local/share/…`), 로그는 그 안 `logs/`(Tauri 기본 유지, L4). 코드 변경 없음.
- `productName` = `popEditor`(설치 폴더·시작 메뉴 이름), Cargo 패키지 `popeditor`, lib `popeditor_lib`(Tauri 관례).
- 식별자를 바꾸면 데이터 폴더·설치 레지스트리가 갈라져 기존 사용자 데이터가 안 보인다 → v0.1.0 전에 확정, 이후 변경은 이전(migration) 코드와 함께만.

### R3 번들러 — 지금 도입: NSIS(Windows) + AppImage(Linux, 단계 7 직전 추가: `bundle.targets: ["nsis", "appimage"]`, L5)
- Linux: 번들러가 현재 OS 에 맞는 것만 고른다. updater 엔드포인트·공개키·서명 키는 Windows 와 같고 `latest.json` 에 `linux-x86_64-appimage` 또는 `linux-x86_64` 가 있어야 한다. deb·rpm 은 만들지 않는다.
- `installMode: "currentUser"` → 관리자 권한·UAC 없이 설치·업데이트, 스모크의 `/S` 무인 설치가 그대로 됨.
- WebView2: `webviewInstallMode: { type: "downloadBootstrapper", silent: true }`(기본값). Windows 11 은 내장, 10 도 대부분 설치돼 있어 설치 파일 크기를 늘리지 않는다. 오프라인 PC 지원 요구가 생기면 `offlineInstaller`(+약 130MB)로 — 도입 조건.
- 설치 화면 언어는 기본(영어). 도입 조건: 한국어 설치 화면 요청 시 `nsis.languages`.

### R4 updater — 지금 도입(F1)
- 플러그인 `tauri-plugin-updater`, **Rust 쪽 `update` 모듈**에서 호출(오류 종류를 타입으로 받아 E_UPDATE_VERIFY 를 정확히 가르기 위함). 화면은 `update_check`·`update_install` 명령만 부른다.
- 엔드포인트: `https://github.com/gloriouslegacy/popEditor/releases/latest/download/latest.json`(초안·프리릴리스는 `latest` 에서 제외됨 — R7 에서 반드시 정식 공개).
- `plugins.updater.pubkey` = 사용자가 만든 공개키(커밋해도 됨). `plugins.updater.windows.installMode: "passive"`.
- `bundle.createUpdaterArtifacts: true` 를 **처음부터** 켜고 CI 도 서명 secret 으로 빌드 → 서명 경로를 릴리스 전에 매 푸시 검증.
- 시점: 화면 shell 이 첫 렌더 뒤 `update_check` 호출(이벤트 경합 없음). 타임아웃 15초, 재시도 없음(다음 실행 때 다시), 인증 없음(공개 피드).
- 결과: 없음 → 표시 없음 / 있음 → 알림줄 `새 버전 <x.y.z>` / 실패 → 상태줄 `업데이트를 확인하지 못했습니다` + 로그(원인·URL). "지금 재시작" → 내려받기·서명 검증·NSIS passive 설치·재시작, 서명 실패 → E_UPDATE_VERIFY. "나중에" → 이번 실행 동안 숨김.
- 실패 모드 측정: 로그 `update:` target 에 결과·HTTP 상태·경과 ms·세션 ID.

### R5 단일 인스턴스 — 지금 도입
`tauri-plugin-single-instance` 를 **첫 번째 플러그인**으로 등록. 콜백에서 기존 창 `unminimize`·`show`·`set_focus`. 두 번째 프로세스는 즉시 종료.

### R6 버전 원천 — 지금 도입: `app/src-tauri/Cargo.toml` `[package] version` 한 곳
- `tauri.conf.json` 은 `version` 을 쓰지 않는다(없으면 Cargo 버전 사용). `package.json` 은 `"private": true`, version 은 의미 없음 표시용 `0.0.0`.
- 1단계 개발 중 버전 = `0.0.1`(artifact 가 정식 0.1.0 과 헷갈리지 않게). 릴리스 단계에서 `0.1.0` 으로 올린다.
- 버전을 올리면 `Cargo.lock` 의 자기 패키지 버전도 바뀌므로 로컬 `cargo check` 후 함께 커밋. CI 는 `--locked` 를 쓰지 않는다.
- 화면 표시 버전은 `ipc` 의 앱 정보(`getVersion`) — 상태줄 오른쪽.

### R7 CI·릴리스 워크플로
**ci.yml — 지금 도입(첫 구현 단계)**. 트리거 `pull_request`, `push: main`, `workflow_dispatch`. job 1개 `windows`(`runs-on: windows-2022` 고정, `shell: pwsh`, `permissions: contents: read`):
1. checkout → setup-node 22(`cache: npm`, `cache-dependency-path: app/package-lock.json`) → `dtolnay/rust-toolchain@stable`(components clippy, rustfmt) → `Swatinem/rust-cache@v2`(`workspaces: app/src-tauri -> target`).
2. `npm ci` → `npm run typecheck` → `npm run lint` → `npm test`(모두 `working-directory: app`).
3. `cargo fmt --check` → `cargo clippy --all-targets -- -D warnings` → `cargo test`(`working-directory: app/src-tauri`).
4. `npm run tauri build`(env `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
5. WebView2 설치 여부를 레지스트리에서 읽어 로그로만 출력(실패시키지 않음).
6. `app/scripts/smoke.ps1 -Installer <bundle/nsis/*-setup.exe>`(R8).
7. `actions/upload-artifact@v4`: 설치 파일 + `.sig`, 이름 `popEditor-<짧은 sha>`, 보관 14일. 실패 시(`if: failure()`) 스모크 표식 JSON·앱 로그 폴더도 업로드.
- (대체됨, 2026-12-09) ~~Linux job 없음: apt 의존(webkit2gtk) 실패 지점을 뺌.~~ 단계 7 직전에 `ubuntu-24.04` 고정 job 을 더한다(L6): 빌드 + `smoke.sh` 만 하고 검사(fmt·clippy·test)는 개발 PC 에서 같은 OS 로 이미 돌린다. 한 번의 수동 실행에 Windows·Linux job 이 같이 돌아 "CI 1~2회" 결정을 지킨다. apt 목록은 첫 실행에서 확인(`libwebkit2gtk-4.1-dev librsvg2-dev libdbus-1-dev patchelf xdg-utils xvfb dbus jq` + 한글 입력용 `ibus-gtk3 fcitx5-frontend-gtk3`).
- Windows 에서만 컴파일되는 `cfg(windows)` 코드는 3·4단계가 검사.
- (대체됨, 2026-12-16) ~~release.yml 모양 제안: tauri-action·`releaseDraft`·`includeUpdaterJson` 으로 OS job 마다 초안에 올림~~ — 두 job 의 `latest.json` 합치기가 [추정] 이라 쓰지 않고, 아래처럼 ci.yml 을 재사용해 artifact 로 모은 뒤 직접 조립한다.
- ci.yml 최종 모양(단계 7): 트리거는 `workflow_dispatch`·`workflow_call`(secret 2개 required 선언), 자동 트리거 없음. job `windows`(windows-2022, 검사 6종 → `tauri build -- --bundles nsis` → `smoke.ps1` → artifact `popEditor-windows-<짧은 sha>`)·`linux`(ubuntu-24.04, apt → `tauri build -- --bundles appimage` → AppImage 1개 확인 → 입력기 모듈(`im-ibus.so`·`im-fcitx5.so`) 검사 → `smoke.sh`(AppImage 를 늘 추출해 실행, `APPIMAGE_EXTRACT_AND_RUN=1`) → artifact `popEditor-linux-<짧은 sha>`). 실패 때만 진단 artifact(스모크 표식·로그).

**release.yml — 도입 조건: 1단계 F1~F11 모두 완료 + 사용자가 v0.1.0 승인.** 트리거 `push: tags: v*`, 기본 `permissions: contents: read`(publish job 만 `contents: write`), concurrency 그룹 `release-<ref>`(`ci-` 로 시작하면 호출한 ci.yml 과 겹쳐 취소됨). job 3개:
1. `verify`(ubuntu-24.04, 10분): 태그가 정식 꼴 `vX.Y.Z` 이고 `v` + Cargo 버전과 같은지(다르면 두 값을 출력하고 실패) · `docs/release-notes/<태그>.md` 가 비어 있지 않은지 · `docs/guide/index.html`·`docs/guide/en/index.html` 존재 · `node --test app/scripts/latest-json.test.mjs`. 빌드(약 1시간) 전에 실패시켜 아무것도 만들지 않는다.
2. `build`(needs verify): `uses: ./.github/workflows/ci.yml`, secret `TAURI_SIGNING_PRIVATE_KEY`·`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 두 개만 명시 전달(`secrets: inherit` 쓰지 않음). 스모크까지 통과해야 다음으로 간다.
3. `publish`(needs verify·build, ubuntu-24.04, 20분):
   1. artifact `popEditor-{windows,linux}-*` 를 한 폴더로 내려받음.
   2. `app/scripts/latest-json.mjs` 로 `latest.json` 조립: 키 `windows-x86_64`(`-setup.exe`)·`linux-x86_64`(`.AppImage`), 각 파일이 1개이고 파일명에 버전이 들었는지, `.sig` 존재, `tauri.conf.json` 의 updater 공개키로 `.sig` 서명(minisign Ed25519) 검증, 엔드포인트가 이 레포 `latest/download/latest.json` 하나인지 확인.
   3. 실사용자 가이드 zip `popeditor-guide-<버전>.zip`(`docs/guide` 전체).
   4. 같은 태그의 릴리스가 이미 있으면(초안 포함) 지우지 않고 중단 — 사람이 정리하고 다시 실행.
   5. 초안 생성 + 자산 6개(설치 파일·`.sig`·AppImage·`.sig`·`latest.json`·가이드 zip)를 올리고, 올린 이름이 기대 목록과 같은지 대조(반쯤 올라간 릴리스가 `latest` 가 되지 않게).
   6. 바로 공개: `gh release edit <태그> --draft=false --latest`(U1, 2026-12-16 사용자 확정 — 초안에서 멈추지 않으므로 태그 전에 가이드·노트·버전 확인을 끝낸다).
   7. 피드 확인: 앱이 읽는 주소로 `latest.json` 을 받아 `version` 과 두 OS 키를 확인(주소가 새 릴리스를 가리키기까지 걸릴 수 있어 10초 간격 6회).
- 첫 실행 위험 줄이기: 빌드·스모크는 ci.yml 로 이미 통과한 것을 재사용한다. 새로 처음 돌아가는 부분은 verify·publish 뿐.

**운영 주의**
- CI 예산(1~2회)은 전체 실행만 센다. 실패한 job 만 다시 돌리는 것은 1회로 안 센다(2026-12-16 사용자 확정).
- "모든 job 다시 돌리기"는 쓰지 않는다: 이미 올라간 artifact 와 이름이 충돌한다. 실패 job 만 다시 돌린다.
- 피드 확인이 실패하면 릴리스는 이미 공개 상태다. 사람이 `latest.json` 을 확인하고, 잘못됐으면 `gh release edit <태그> --prerelease` 로 `latest` 에서 내린다(R9). 고친 뒤에는 새 태그(다음 패치 버전)로 낸다.
- 같은 태그 릴리스가 이미 있어 중단되면 초안·릴리스를 사람이 지우거나 이름을 바꾼 뒤 다시 실행한다.

**위험 수용(단계 7, 사용자 1인 관리)**
- AppImage 번들러가 빌드 중 내려받는 외부 도구(linuxdeploy 등)는 해시로 고정할 수 없다. 서명 키 env 가 있는 job 안에서 실행된다 — 수용.
- cargo·npm 의 빌드 스크립트(의존 패키지)도 같은 job 에서 서명 키 env 아래 실행된다 — 수용. 완화: 서드파티 action 은 커밋 sha 고정, `actions/*` 는 메이저 태그, 서명 secret 은 build 단계 env 로만.
- 태그 보호 규칙과 GitHub environment 필수 승인은 지금 설정돼 있지 않다(관리자 1명이라 효과가 작음, 설정 여부는 v0.1.0 태그 승인 때 사용자에게 묻는다). 설정하지 않으면 태그 푸시 권한이 곧 릴리스 권한이다.

### R8 스모크 — 지금 도입: 환경변수 스모크 모드 + 표식 파일
배포 바이너리 그대로를 시험한다(빌드 플래그 없음). 환경변수 `POPEDITOR_SMOKE_OUT=<경로>` 가 있을 때만 켜진다.

| 변수 | 의미 |
|---|---|
| `POPEDITOR_SMOKE_OUT` | 표식 JSON 경로(있으면 스모크 모드) |
| `POPEDITOR_SMOKE_HOLD=1` | 첫 화면 뒤 종료하지 않고 두 번째 실행을 기다림(T1.5) |
| `POPEDITOR_SMOKE_DATA_DIR` | 데이터 폴더 덮어쓰기(T1.2) |
| `POPEDITOR_SMOKE_UPDATE_URL` | 업데이트 피드 덮어쓰기(T1.3·T1.4, 다음 릴리스의 T1.6) |
| `POPEDITOR_SMOKE_AUTO_UPDATE=1` | 업데이트가 있으면 "지금 재시작"을 자동 선택 |

- 스모크 모드에서는 OS 대화상자 대신 표식에 기록하고 종료(종료 코드 0 정상, 2 E_DATA_DIR).
- 표식 JSON(필드 추가만 허용, 삭제·의미 변경 금지 — **v0.1.0 바이너리에 굳는 계약**): `{ "v":1, "version", "screen", "dataDir", "dataDirExists", "update": "none|available:<ver>|failed|E_UPDATE_VERIFY|installing", "error": null|"<코드>", "secondInstance": bool }`.
- 화면 shell 은 첫 렌더 + 업데이트 확인이 끝나면 `smoke_ready({screen, update})` 를 부른다(스모크 모드가 아니면 아무것도 안 함). 이것으로 웹뷰 로드·React 렌더·IPC·데이터 폴더를 한 번에 확인.
- 보안: 피드를 바꿔도 내장 공개키 서명 검증은 그대로라 악성 업데이트 설치 경로가 생기지 않는다.

Linux 스모크(L8, 단계 7 직전): `app/scripts/smoke.sh <AppImage 또는 로컬 바이너리 경로>` — `dbus-run-session -- xvfb-run` 안에서 T1.1 → T1.3 → T1.4 → T1.5 → T1.2 순. 환경변수·표식 계약은 위와 같다. 추가 ①: `XDG_DATA_HOME` 을 막힌 경로로 → 종료 2, `E_DATA_DIR`. 추가 ②: T1.5 동안 PATH 앞에 가짜 `claude` 를 두어 받은 환경에 `APPDIR` 경로가 없는지 본다(T1.7). 피드 고정본에 `linux-x86_64` 항목을 더한다(같은 url·서명, CI 전에 main 에 푸시).

`smoke.ps1` 단계(각 단계 타임아웃, 실패 시 표식·로그 경로 출력):
1. `<setup>.exe /S /D=<RUNNER_TEMP>\popEditor` 무인 설치(180초). 지정 폴더에 없으면 `%LOCALAPPDATA%` 아래에서 찾는다.
2. 설치 폴더의 `*.exe`(uninstall 제외) 1개를 앱으로 잡는다(실행 파일 이름 규칙에 기대지 않음).
3. **T1.1**: 스모크 모드 실행 → 90초 안 종료·표식 `screen=home`, `version` = Cargo 버전, `dataDirExists=true`, 실제 폴더 존재.
4. **T1.3**: `UPDATE_URL=https://127.0.0.1:9/latest.json` → `update=failed`, `screen=home`(작업 계속).
5. **T1.4(선행)**: `UPDATE_URL` = raw.githubusercontent 의 `app/scripts/fixtures/update-feed.json`(main 기준), `AUTO_UPDATE=1` → `update=E_UPDATE_VERIFY`, 앱 버전 그대로. 고정본은 버전 `99.0.0`, 내려받을 파일 = 같은 폴더의 작은 더미 파일, 서명 = **버림 키**로 만든 정상 형식 서명(키 ID 불일치로 반드시 거부). 피드 파싱·버전 비교·HTTPS·검증 거부 경로를 릴리스 전에 확인.
6. **T1.5**: `HOLD=1` 로 A 실행 → 표식 대기 → B 실행 → B 가 15초 안 종료, A 표식 `secondInstance=true` 후 A 종료.
7. **T1.2**: `SMOKE_DATA_DIR` = 파일로 막아 둔 경로 → 종료 코드 2, 표식 `error=E_DATA_DIR`. (실제 OS 대화상자 모양은 사용자 수동 확인 1회.)
- 5단계 고정본 URL 은 `main` 기준이라 고정본을 처음 넣는 커밋은 main 에 직접 푸시해야 PR 에서 통과(이후 불변).

### R9 업데이트 실측(F1 완료 기준의 "이전→새 버전") — 도입 조건: v0.1.0 다음 릴리스 태그
v0.1.0 전에는 태그·릴리스가 없어 GitHub 피드로 두 버전을 잇는 실측을 할 수 없다. 그 전 단계에서 할 수 있는 것은 R8 의 T1.3·T1.4(선행)까지.
- 다음 릴리스(v0.1.1 또는 v0.2.0) release.yml 5단계 공개 직후 `update-e2e`:
  1. `gh release download v0.1.0 -p '*-setup.exe'` → 무인 설치.
  2. 데이터 폴더에 표지 파일 1개 생성.
  3. 스모크 모드 + `AUTO_UPDATE=1`(피드는 기본 = 실제 `latest`) → 새 버전 내려받기·설치.
  4. 설치된 exe 의 ProductVersion 이 새 버전이 될 때까지 180초 폴링, 남은 프로세스 종료.
  5. 스모크 모드 재실행 → `version` = 새 버전, 표지 파일 존재 → **T1.6**·F1 완료.
- 실패 시 롤백(R7 운영 주의의 피드 확인 실패 때도 같음): `gh release edit <새 태그> --prerelease` → `latest` 가 v0.1.0 으로 돌아가 사용자에게 업데이트가 안 나간다. 원인은 artifact 로그로.
- Linux: AppImage 로 같은 실측을 한다. updater 2.14.1 이 `APPIMAGE` 경로를 대상으로 잡고 ELF 확인·교체 실패 때 되돌리기를 하며 [실측: 플러그인 소스], 쓰기 권한 없는 폴더에서는 `E_UPDATE_DOWNLOAD` 가 뜰 수 있다 [추정] → 릴리스 노트에 "홈 폴더에 두세요". 서명 대상이 AppImage 자체인지 `.tar.gz` 인지는 첫 빌드에서 확인 [추정].
- 그래서 F1 상태: 1단계 동안 "구현 완료, T1.6 은 다음 릴리스에서 검증"으로 둔다(메인이 명세 상태 줄 처리).

### R10 첫 실행 실패 요인과 대책(구현 발주에 그대로 넘김)
| 요인 | 대책 |
|---|---|
| `createUpdaterArtifacts: true` 인데 서명 키 env 없음 → 빌드 실패 | 첫 CI 전에 secret 2개 등록(사용자). 로컬 번들 빌드는 env 설정 또는 `--no-bundle` |
| 키 secret 붙여넣기 오류(줄바꿈 누락)·빈 암호 | 키에 암호를 걸고, 키 파일 내용 전체를 그대로 붙여넣기. 암호 secret 도 등록 |
| 아이콘 없음 → Windows 리소스 단계 실패 | `tauri icon` 으로 만든 `icons/` 를 커밋(발주 완료 기준) |
| lock 불일치 → `npm ci` 실패 | `package-lock.json`·`Cargo.lock` 커밋, 로컬 `npm ci` 로 확인 |
| 러너 이미지 변동 | `windows-2022` 고정 |
| 태그·버전 불일치 | release.yml `verify` job 에서 즉시 검사(정식 꼴 `vX.Y.Z` 포함) |
| 릴리스 쓰기 권한 | `publish` job 만 `permissions: contents: write` |
| `latest` 가 초안·프리릴리스를 무시 | publish 의 `--draft=false --latest` + 피드 확인 |
| 웹뷰 빈 화면·IPC 차단 | CSP `null`(baseline D6), 스모크가 `smoke_ready` 로 IPC 까지 확인, 실패 시 로그 artifact |
| tauri-action 이 `tauri` 스크립트 필요 | `package.json` `"tauri": "tauri"` + devDep `@tauri-apps/cli` |
| AppImage 도구(linuxdeploy·AppRun)를 빌드 중에 내려받다 실패 | 그 job 만 다시 실행 |
| `latest.json` 에 한 OS 만 들어감 | `latest-json.mjs` 가 두 OS 파일·`.sig` 가 각각 1개씩 없으면 실패(초안도 안 만듦), 공개 뒤 피드 확인이 두 키를 다시 봄 |
| 한글 입력 모듈 누락 | 빌드 뒤 AppDir 에 `im-ibus.so` 와 fcitx5 모듈이 있는지 검사 |

## 근거

- NSIS currentUser 는 업데이트마다 UAC 가 없고 무인 설치가 단순해 스모크·자동 업데이트 둘 다 실패 지점이 적다.
- 스모크를 표식 파일로 하면 UI 자동화 도구(드라이버 버전 맞추기)가 필요 없고, 같은 장치가 다음 릴리스의 업데이트 실측(R9)까지 재사용된다.
- 서명 빌드와 스모크를 1단계 내내 매 푸시 돌리면 릴리스 날 처음 실행되는 단계가 업로드·공개 둘로 줄어 "1~2회 시도" 요구에 맞는다.

## 검토한 대안

| 항목 | 대안 | 트레이드오프 | 판정 |
|---|---|---|---|
| 배치 | Tauri 기본(레포 루트에 package.json·src·src-tauri) | 문서·예제와 경로 일치 / 루트에 약 10개 파일이 docs·prototype 과 섞임 | 기각(루트 최소화) |
| 번들러 | MSI(WiX) | 기업 배포 도구 친화 / 관리자 권한·업데이트마다 UAC, 버전 숫자만 | 기각 |
| WebView2 | offlineInstaller | 오프라인 설치 / +약 130MB | 도입 조건 |
| updater 호출 | JS 플러그인(`check()`·`downloadAndInstall()`) | 코드 적음 / 오류가 문자열이라 서명 실패 판별 불안정 | 기각 |
| 버전 원천 | 태그에서 빌드 때 주입 | 버전 커밋 불필요 / 로컬 빌드 버전이 틀림 | 기각 |
| 서명 artifact | 릴리스 때만 켬(CI 는 secret 없이) | 1단계 동안 secret 불필요 / 서명 경로가 릴리스 날 처음 실행 | 기각 |
| 스모크 | tauri-driver + WebdriverIO | 실제 클릭 시나리오 / msedgedriver 버전 맞추기가 첫 실행 실패 단골 | 도입 조건: 화면 흐름 E2E 가 필요할 때(F5 이후) |
| 업데이트 실측 | 로컬 http 피드 | 릴리스 없이 실측 / 배포 바이너리에 insecure transport 허용이 들어감 | 기각 |
| 업데이트 실측 | 다음 릴리스에서 프리릴리스 테스트 태그로 공개 전 실측 | 사용자 노출 0 / 태그·릴리스 객체 추가 | 대안(사용자 선택 가능) |

## 결과

- 영향 모듈: `app/src-tauri`(boot·update·smoke·storage·platform), `app/src/shell`, `app/src/ipc`, `.github/workflows`.
- 사용자 직접 할 일: ① `npx tauri signer generate -w ~/.tauri/popeditor.key`(암호 설정) — 개인키·암호는 레포 밖 안전한 곳에 백업(잃으면 기존 설치본이 이후 업데이트를 못 받음, **되돌릴 수 없음**) ② 레포 Settings → Secrets → Actions 에 `TAURI_SIGNING_PRIVATE_KEY`(키 파일 내용 전체), `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 등록 ③ 공개키(`.pub` 내용)를 메인에게 전달(설정 파일에 커밋) ④ 앱 아이콘 원본 1024×1024 PNG 제공(없으면 임시 아이콘) ⑤ Windows PC 에서 artifact 설치본으로 E_DATA_DIR 대화상자 모양·SmartScreen 경고 1회 수동 확인 ⑥ 릴리스 단계에서 `v0.1.0` 태그 푸시 승인.
