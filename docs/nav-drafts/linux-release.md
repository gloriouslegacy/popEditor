# Linux 배포(AppImage) 구조안 — 초안
상태: 초안      날짜: 2026-12-09
근거: 요구사항 C9·C11·Q4·V5(2026-12-09 사용자 확정) · release.md R1~R10 · baseline D3·D4·D6 · spec F1·F2·F9
표시: `[실측]` 코드·소스·실행으로 확인 · `[추정]` · `[모름]`. Rust 경로는 `app/src-tauri/` 기준. 대상은 x86_64 만(arm64 는 요청이 있을 때).

## 1. 지금 상태

### 막는 것
| # | 문제 | 근거 |
|---|---|---|
| B1 | API 키가 메모리에만 저장돼 재시작하면 사라진다(저장 성공으로 보임) | `src/platform/other.rs:64-88` [실측] |
| B2 | 데이터 폴더를 못 만들면 안내 없이 죽는다. Linux 는 로그 폴더가 데이터 폴더 안(`~/.local/share/<식별자>/logs`)이라 로그 플러그인이 setup 보다 먼저 실패한다 | 12-04 로컬 release 바이너리를 막힌 `XDG_DATA_HOME` 으로 실행 → `PluginInitialization("log")` 패닉, 종료 101, 표식 없음 [실측]. 지금 코드도 순서가 같다(`src/lib.rs:40,65,91`) |
| B3 | 치명 대화상자가 없다(로그만) | `src/platform/other.rs:9-12` [실측] |
| B4 | AI CLI 가 AppImage 의 환경변수를 물려받는다 | `src/ai/exec.rs:90-107` 은 키 env 만 지움. Tauri 가 쓰는 AppRun 에 `LD_LIBRARY_PATH`·`PATH`·`PYTHONHOME`·`XDG_DATA_DIRS` 등을 바꾸는 문자열이 있다 [실측]. CLI 가 실제로 깨지는지는 [모름] |
| B5 | AppImage 안에서 한글 입력이 안 될 수 있다 | 번들 스크립트가 `GTK_IM_MODULE_FILE` 을 번들 안 목록으로 바꾸고 빌드 PC 의 immodules 만 복사한다 [실측]. 러너에 ibus·fcitx 모듈이 없으면 빠진다 [추정] |
| B6 | 번들 대상이 `nsis` 뿐, CI 에 Linux job·Linux 스모크 없음 | `tauri.conf.json:39`, `.github/workflows/ci.yml:17` [실측] |
| B7 | 스모크 피드에 Linux 항목이 없어 T1.4 가 서명 검증까지 못 간다 | `app/scripts/fixtures/update-feed.json` 은 `windows-x86_64` 만 [실측] |
| B8 | 설정 화면 문구가 "Windows 자격 증명 관리자" | `app/shared/messages.ko.json:147` [실측]. 목업 `prototype/index.html:236` 도 같음 |

### 이미 되는 것
- 업데이트 코드는 그대로 쓴다. updater 2.14.1 이 `APPIMAGE` 경로를 대상으로 잡고, 받은 파일이 ELF 인지 보고, 교체 실패 때 이전 파일로 되돌린다. 재시작도 AppImage 경로로 한다 [실측: 플러그인·tauri 소스].
- 내려받기에는 제한 시간이 없다(확인만 15초) [실측: updater 소스 `timeout: None`]. 100MB 안팎 AppImage 도 끊기지 않는다. `src/update.rs:13` 주석은 "내려받기"도 15초라고 적혀 있어 틀림.
- 프로세스 그룹 종료, CLI 탐색, 원자적 쓰기, `popasset://` 주소 분기(`app/src/ipc/assets.ts:16`)는 Linux 로 개발·테스트해 왔다 [실측].
- 단일 인스턴스는 D-Bus 세션으로 동작한다. 세션 버스가 없으면 중복 실행을 막지 못한다 [실측: 플러그인 소스].
- 키 읽기 실패는 그 행만 "키 없음"으로 보이고 앱은 계속된다(`src/settings/commands.rs` `shown_last4`) [실측].

## 2. 결정안

### L1 키 저장: `dbus-secret-service` 4.2 (`crypto-rust`) — 지금
| | 권장: `dbus-secret-service` | 대안: `keyring` 4.2 |
|---|---|---|
| 라이선스 | MIT OR Apache-2.0 [실측] | MIT OR Apache-2.0 [추정] |
| 추가 의존 | `dbus` 는 tao 가 이미 씀 [실측]. 새로 드는 것은 본체와 암호화용 순수 Rust 크레이트(aes·cbc·hkdf·num 등) | zbus 5(이미 있음) + secret-service 5 + keyring-core + 저장소 크레이트 |
| 잠금 해제 창 대기 | 초 단위 상한, 0 이면 창 없이 실패 [실측] | 상한 지정 방법 [모름] |
| 호출 방식 | 동기 — 지금 `cred_*` 시그니처 그대로 | 동기 [추정] |
| Mac 으로 넓힐 때 | `mac_cred.rs` 하나(약 60줄 [추정])와 크레이트 1개 추가 | 코드 거의 없음(키체인 포함) |
| 포기하는 것 | Mac 때 파일 하나 더 | 이미 검증한 `windows_cred.rs` 와 구현이 겹침 |

- `oo7` 은 뺀다. 파일 저장으로 넘어가는 경로가 있어 "저장소 없으면 거부"와 맞추기 어렵다 [추정].
- 저장 위치는 **기본(default) 컬렉션만**. `get_any_collection` 은 쓰지 않는다 — 메모리뿐인 session 컬렉션으로 넘어가 B1 이 되풀이된다 [실측: 크레이트 소스]. 기본 컬렉션이 없으면 새로 만들지 않고 실패.
- 항목 속성 `{application: "popeditor", target: <target>}`, 덮어쓰기 켬. **되돌리기 어려움**: 바꾸면 저장한 키를 못 찾는다.
- 전송은 `EncryptionType::Dh`. 평문 세션은 D-Bus 기록에 키가 남을 수 있다.
- 잠긴 키링: 시작 때 OS 잠금 해제 창을 최대 30초 기다린다. 닫거나 시간이 지나도 앱이 스스로 다시 묻지 않는다(대기 0). API 키 칸에 `잠김`·`잠금 풀기` 버튼을 보이고, 그 버튼을 누를 때만 창을 다시 띄운다. 잠긴 동안 키 저장·삭제는 막고 API 키 방식 제공자는 사용 불가(인증 방식 유지, 자동 전환 없음). 계정 로그인은 그대로. 저장한 키가 하나도 없으면 시작 때 창이 뜨지 않고 [추정], 첫 키 저장을 누를 때 창을 띄운다(거절하면 E_KEYSTORE). 잠긴 채 키 유무를 알 수 있는지는 N1 첫 단계에서 gnome-keyring 으로 확인, KWallet 은 [모름]. → §6 질문 2 (2026-12-09 사용자 확정)
- 실패는 모두 `E_KEYSTORE`, 인증 방식은 계정 로그인 유지(기존 동작). 원인에는 오류 종류만 싣고 비밀은 넣지 않는다. 재시도 없음.
- `cargo test` 는 메모리 대역을 쓴다(개발자 키링을 건드리지 않게). 실제 왕복은 `#[ignore]` 테스트로 두고 `dbus-run-session` + `gnome-keyring-daemon --unlock` 안에서 돌린다(개발 PC 에 둘 다 있음 [실측]).

### L2 CLI 실행 환경 정리 — 지금
- `platform::prepare_child` 안에서 처리해 `ai` 는 바꾸지 않는다. `APPDIR` 이 절대 경로일 때만 동작하고, 아니면 아무것도 안 한다.
- 규칙: 값에 `APPDIR` 경로가 든 변수는 `:` 로 나눠 그 아래 항목과 빈 항목을 뺀다. 남는 게 없으면 변수를 지운다. 변수 이름 목록에 기대지 않아 AppRun 이 바뀌어도 맞다.
- 경로가 아닌 `APPDIR`·`APPIMAGE`·`ARGV0`·`OWD`·`GTK_THEME`·`PYTHONDONTWRITEBYTECODE` 는 지운다. `/bin/kill` 실행에도 같은 정리를 쓴다.
- 앱은 작업 폴더를 바꾸지 않는다. 번들 안 WebKit 의 경로가 상대 경로(`././`)로 바뀌어 있다 [실측]. 지금 바꾸는 코드 없음 [실측]. CLI 는 이미 따로 정한 작업 폴더에서 돈다.
- PATH: 아이콘으로 실행하면 셸 설정(nvm 등)이 빠질 수 있다 [추정]. 알려진 폴더는 `~/.local/bin`·`~/.npm-global/bin` 둘 [실측]. nvm 폴더 추가는 **도입 조건**: 단계 7 실측이나 사용자 보고에서 "설치했는데 미설치"가 나올 때.
- 단계 6(F9) "폴더 열기"도 자식 프로세스라 같은 정리를 거쳐야 한다.

### L3 치명 대화상자와 로그 폴더 실패 — 지금
- `fatal_dialog`: `gtk` 0.19 의 MessageDialog 를 직접 띄운다. tauri 가 이미 쓰는 크레이트라 새로 드는 것이 없다(MIT) [실측]. 포기하는 것: tauri 가 gtk 버전을 올리면 함께 올려야 한다.
- 대안 `zenity` 실행: 코드는 비슷하지만 없는 배포판이 있다 → 기각.
- B2: 로그 플러그인을 setup 안에서 붙이고, 실패하면 로그 폴더 경로로 `abort_data_dir` 를 부른다(대화상자 후 1, 스모크는 2). 등록 순서는 single-instance → (setup) log → updater. tauri 가 설정의 창을 setup 전에 만들며 데이터 폴더를 만들다 실패하므로, 메인 창은 `create:false` 로 두고 setup 끝에서 만든다. setup 전 로그는 남지 않는다.

### L4 데이터 폴더 — 코드 변경 없음
- 데이터 `$XDG_DATA_HOME/<식별자>`(보통 `~/.local/share/io.github.gloriouslegacy.popeditor`), 로그는 그 안 `logs/` [실측]. 로그를 밖으로 빼지 않는다(Tauri 기본 유지). `logs` 는 데이터 하위 폴더 이름으로 쓰지 않는다.

### L5 번들·업데이트 — 단계 7 직전
- `bundle.targets: ["nsis", "appimage"]` 한 줄. 번들러가 현재 OS 에 맞는 것만 고른다 [실측]. 별도 `tauri.linux.conf.json` 은 만들지 않는다.
- updater 엔드포인트·공개키·서명 키는 Windows 와 같은 것. `latest.json` 에 `linux-x86_64-appimage` 또는 `linux-x86_64` 가 있어야 하고 앞의 것을 먼저 찾는다 [실측].
- 서명 대상이 AppImage 자체인지 `.tar.gz` 인지는 첫 빌드에서 확인 [추정: 자체]. updater 는 둘 다 설치할 수 있다 [실측].
- AppImage 를 쓰기 권한 없는 폴더에 두면 교체가 실패해 `E_UPDATE_DOWNLOAD` 가 뜬다 [추정]. 릴리스 노트에 "홈 폴더에 두세요"를 적는다.
- deb·rpm 은 만들지 않는다(C11 은 AppImage 만).

### L6 빌드 러너: `ubuntu-24.04` 고정 — 단계 7 직전
| 러너 | glibc 하한 | WebKitGTK | 판정 |
|---|---|---|---|
| ubuntu-22.04 | 2.35 [추정] | 2.50.4 [실측] | 기각 — GitHub 이 4월 17일 지원 종료 공지 [실측], 2027년으로 봄 |
| **ubuntu-24.04** | 2.39 [추정] | 2.52.6 — 개발 PC 와 같은 버전 [실측] | 권장 |
| ubuntu-26.04 | 2.43(개발 PC 와 같은 OS) | 2.52.6 [실측] | 기각 — 실행되는 PC 가 크게 줄어듦 |
- 지원: Ubuntu 24.04 이상, Debian 13, 최근 Fedora. Ubuntu 22.04·Debian 12 는 실행 안 됨 [추정]. → §6 질문 1
- 개발 PC(glibc 2.43 [실측])에서 만든 AppImage 는 배포하지 않는다.
- apt(첫 실행에서 확인 [추정]): `libwebkit2gtk-4.1-dev librsvg2-dev libdbus-1-dev patchelf xdg-utils xvfb dbus jq` + 한글 입력용 `ibus-gtk3 fcitx5-frontend-gtk3`(B5).
- 포기하는 것: WebKit 이 AppImage 안에 굳어, 보안 수정도 우리가 새로 릴리스해야 전달된다.

### L7 WebKitGTK 화면·편집 확인
줄바꿈은 Rust 가 정하므로(render.md R1) 엔진 차이는 글자 폭·입력·이벤트에 남는다.
- 개발 중(단계 4·5): 개발 PC 에서 `npm run tauri dev`. 번들 빌드가 아니라 사용자 결정과 충돌하지 않고, 러너와 같은 WebKitGTK 버전이다.
- 확인 목록: ① SVG 글자 폭과 Rust 폭 차이 0.5px 이내 ② **한글 조합 입력**(ibus, Wayland·X11) ③ 드래그·크기 조절 ④ 색 선택 칸 ⑤ 파일 선택·끌어 놓기 ⑥ 내장·업로드 폰트 표시 ⑦ 배율 125·150%.
- AppImage 로 다시 볼 것(단계 7): ②, 빈 화면 여부, CLI 3종 상태.
- NVIDIA 등에서 빈 화면이 보고되면 `WEBKIT_DISABLE_DMABUF_RENDERER=1` 을 안내한다 [추정]. 기본으로 켜지 않는다.

### L8 Linux 스모크: `app/scripts/smoke.sh`(bash + jq) — 단계 7 직전
- 인자는 실행 파일 경로 하나(AppImage 또는 로컬 바이너리). `dbus-run-session -- xvfb-run` 안에서 T1.1 → T1.3 → T1.4 → T1.5 → T1.2. 환경변수·표식 계약(R8)은 그대로.
- 추가 ①: `XDG_DATA_HOME` 을 막힌 경로로 → 종료 2, `E_DATA_DIR`(B2).
- 추가 ②: T1.5 동안 PATH 앞에 가짜 `claude` 를 두어 받은 환경을 파일로 남기고, `APPDIR` 경로가 없는지 본다(B4). 앱 코드는 바꾸지 않는다.
- 대안: `smoke.ps1` 공용화. 판정 코드가 하나가 되지만 개발 PC 에 pwsh 가 없어 [실측] CI 전에 시험할 수 없다 → 기각.
- 피드 고정본에 `linux-x86_64` 추가(같은 url·서명). 내려받은 뒤 설치 전에 거부되므로 새 파일은 필요 없다. CI 전에 main 에 푸시돼 있어야 한다.

## 3. platform 파일 나누기
| 안 | 내용 | 판정 |
|---|---|---|
| A. `other.rs` 에 다 넣기 | 파일 추가 없음. 223줄에 키링·대화상자·환경 정리·테스트가 더해져 350줄을 넘고, Linux 전용 크레이트가 Mac 컴파일을 막는다 | 기각 |
| **B. Linux 전용만 새 파일** | 아래 표. Mac 파일은 만들지 않음 | 권장 |
| C. unix·linux·macos 로 전면 분리 | 이름은 깔끔하지만 macos 파일에 넣을 내용이 없음 | 도입 조건: Mac 배포 결정 |

| 파일 | 조건 | 무엇이 바뀔 때 수정되는가 |
|---|---|---|
| `other.rs`(유지) | `not(windows)` | Unix 공통 프로세스·CLI 폴더 규칙. Mac 의 대화상자(로그만)·키 저장(Unsupported → E_KEYSTORE), 테스트용 메모리 저장소도 여기 |
| `linux.rs`(새) | `target_os = "linux"` | GTK 대화상자, AppImage 환경변수 |
| `linux_cred.rs`(새) | `target_os = "linux"` | Secret Service 크레이트·항목 속성·잠금 정책 |

- N1 까지는 `mod.rs` 시그니처가 그대로라 `ai`·`settings`·`boot` 호출부가 바뀌지 않는다. 잠김 상태(N1b)는 `ai`·`settings`·`jobs/select.rs`·`lib.rs` 를 함께 바꾼다. 새 크레이트 2개는 `[target.'cfg(target_os = "linux")'.dependencies]` 에만 둔다.
- Mac 을 나중에 더할 때(V5): `mac_cred.rs`·`mod.rs`·`Cargo.toml`·`tauri.conf.json`·워크플로. 기능 모듈은 건드리지 않는다. Mac 컴파일은 확인하지 않는다 [모름].

## 4. 문서 변경안 — 반영 끝(2026-12-09)
다시 반영하지 않는다. 아래는 처음 제안이고 지금 원천은 명세·design 문서다.

**spec**
- 제목·범위: `1단계 (Windows·Linux 데스크톱 앱)`, `대상 OS Windows·Linux(C9)`.
- 공통 데이터 폴더: `Windows %APPDATA%\<식별자>, Linux $XDG_DATA_HOME/<식별자>(없으면 ~/.local/share)`. 앱 창: `Windows 기본 제목줄` → `OS 기본 제목줄`.
- F1 입력: `설치 파일 실행(Windows) · AppImage 실행(Linux, 설치 없음)`. 출력: 시작 메뉴 항목은 Windows 만.
- F1 예외: 데이터 폴더 생성 실패에 `로그 폴더를 만들 수 없을 때도 같다` 추가.
- F1 가정: `Linux 는 x86_64, Ubuntu 24.04 이상(glibc 2.39). AppImage 는 쓰기 가능한 폴더에 있어야 업데이트된다`.
- F1 완료 기준: `Windows·Ubuntu 러너에서 설치 파일과 AppImage 가 빌드되고, 각각 스모크가 통과하며` + 기존 업데이트 문장. 테스트: T1.1~T1.6 을 OS 마다, `T1.7 AppImage 에서 실행한 CLI 환경에 AppImage 경로 없음`, `T1.8 AppImage 에서 한글 조합 입력(수동)`.
- F2 상태 변화: `API 키는 Windows 자격 증명 관리자, Linux 시스템 키링(Secret Service 기본 컬렉션)에 저장. 평문 파일에는 저장하지 않는다`.
- F2 예외: `Linux 키링이 없거나 잠금 해제를 거절 → 저장 거부 E_KEYSTORE, 계정 로그인만`.
- F2 상태 줄: `Linux 키링 왕복은 L1 발주` 추가. 테스트: `T2.7 키링 없음 → 저장 거부·파일에 키 없음`.
- F9: `문서` 폴더를 못 찾으면(Linux) 홈 폴더. E_PATH_TOO_LONG 조건에 `Linux 는 파일 이름 255바이트 초과`(한글은 글자당 3바이트라 85자가 한계, 파일명 규칙만 100자까지 허용 — 단계 6 에서 처리).

**release.md**: 조건의 C9·C11 · R1 에 `smoke.sh` · R2 에 Linux 경로 · R3 을 "NSIS + AppImage"(L5) · R7 "Linux job 없음" 줄을 L6 job 으로 교체 · R8 에 L8 · R9 에 Linux 업데이트 실측 · R10 에 아래 3줄.
- AppImage 도구(linuxdeploy·AppRun)를 빌드 중에 내려받다 실패 → 그 job 만 다시 실행.
- `latest.json` 에 한 OS 만 들어감 → 두 OS job 을 차례로(`needs`) 돌리고, 공개 전에 두 키가 다 있는지 검사. 없으면 초안 유지.
- 한글 입력 모듈 누락 → 빌드 뒤 AppDir 에 `im-ibus.so` 와 fcitx5 모듈이 있는지 검사.

**release.yml 모양**: `windows` → `linux`(needs windows) → `publish`(needs linux: `latest.json` 검사 뒤 `--draft=false --latest`). 각 OS job 안에서 스모크. tauri-action 이 기존 초안의 `latest.json` 에 합치는지는 [추정].

**baseline**: 조건 C9 문장 · D3 platform 행 · D4 platform cfg · D6 로그 위치(Linux 는 데이터 폴더 안). **structure.md**: `app/scripts` 에 `smoke.sh`.
**roadmap**: 제목 `(Windows·Linux)` · 단계 4 와 나란히 `N1~N5` · 단계 7 완료 기준에 `AppImage 스모크·latest.json 두 OS` · 단계 7 확인 목록에 Linux CLI 3종·한글 입력 · 후속 T1.6 을 두 OS 로.

## 5. 구현 발주
| # | 시점 | 완료 기준 | 파일 |
|---|---|---|---|
| N1 | 지금 | 실제 키링 왕복 `#[ignore]` 테스트 통과, 키링 없는 세션에서는 저장 실패(L1, T2.7). 첫 단계에서 잠긴 gnome-keyring 의 키 유무 확인 | `platform/{mod,other,linux_cred}.rs`, `Cargo.toml`, `Cargo.lock` |
| N1b | 지금, N1 뒤(5개 넘으면 나눔) | 잠김 상태·사용 불가 판정·`잠금 풀기` 명령·E_KEY_READ·무료 계정 점 색(Codex·Gemini 초록, Claude 빨강·사용 불가)(T2.1·T2.8 백엔드). platform 부분 완료 | `platform`, `ai/{overview,run}.rs`, `settings/commands.rs`, `jobs/select.rs`, `lib.rs` |
| N1c | 새 디자인을 앱에 적용할 때 | `잠김`·`잠금 풀기` 화면(T2.8 화면) | `features/settings` |
| N2 | 지금, N1 뒤 | 가짜 `APPDIR` 환경에서 띄운 자식에 그 경로가 없음(단위 테스트, L2) | `platform/{mod,other,linux}.rs` |
| N3 | 지금, N2 뒤 | Xvfb 에서 치명 대화상자가 뜨고 닫으면 반환(L3) | `platform/{mod,other,linux}.rs`, `Cargo.toml`, `Cargo.lock` |
| N4 | 지금, N3 뒤 | 막힌 `XDG_DATA_HOME` → 스모크 종료 2·`E_DATA_DIR`(B2) | `lib.rs`, `logging.rs` |
| N5 | 지금 | 설정 화면 키 안내에 OS 이름 없음(§6 질문 3) | `messages.ko.json`, 관련 화면 테스트 |
| N6 | 단계 7 직전 | `smoke.sh` 가 로컬 바이너리로 통과(T1.4 는 고정본 푸시 뒤) | `smoke.sh`, `update-feed.json` |
| N7 | 단계 7 직전, N6 뒤(앞서 libfuse2 없는 Ubuntu 24.04 에서 AppImage 실행 여부 확인) | CI 1회에서 Windows·Linux job 모두 통과 | `tauri.conf.json`, `ci.yml` |
| N8 | 단계 7, N7 뒤 | 초안 릴리스에 두 OS 파일과 두 키가 든 `latest.json` | `release.yml` |

- 문서 반영(§4)은 끝났다. N1·N1b 는 자격 증명을 다루므로 security-reviewer 대상.
- N7 의 Linux job 은 빌드·스모크만 한다(검사는 개발 PC 에서 이미 같은 OS 로 돌림). 두 job 이 한 번의 수동 실행에 같이 돌아 "CI 1~2회" 결정을 지킨다.
- N6 로컬 바이너리는 `cargo build --release --features tauri/custom-protocol` 로 만든다(`tauri build` 아님) [추정].

## 6. 사용자가 정할 것
1. **지원할 Linux 하한** — 권장: Ubuntu 24.04 이상. 선택지: ① 24.04 이상 ② 22.04 이상(러너 지원이 2027년 4월에 끝나 곧 다시 바꿔야 함).
2. **키링이 잠겨 있을 때**(자동 로그인 PC 등) — 권장: 저장한 키가 있으면 앱 시작 때 OS 잠금 해제 창을 띄움. 선택지: ① 띄움, 닫으면 그 실행 동안 다시 묻지 않음 ② 시작 때는 띄우지 않고 "키 없음"으로 표시, 키를 다시 저장할 때만 띄움.
3. **키 안내 문구** — 권장: ① 모든 OS 공통 "키는 이 컴퓨터의 암호 저장소에 저장됩니다. 저장소를 쓸 수 없으면 계정 로그인만 됩니다". ② OS 별 이름 표시(design/ui.md 의 "OS 별로"에 가까움, 화면에 OS 값을 넘기는 코드 추가).

확정 답(2026-12-09 사용자 확정): 질문 1 ① 24.04 이상. 질문 2 시작 때 잠금 해제 창을 띄우고, 닫으면 앱이 다시 묻지 않으며 `잠금 풀기` 버튼으로만 다시 띄움(L1). 질문 3 ① 모든 OS 공통 문구.

## 7. 손대지 않아도 되는 것
`ai`·`settings` 모듈 구조, 업데이트 코드(주석 제외), 스모크 환경변수·표식 계약, `windows*.rs`, 렌더·출력 크레이트, 앱 식별자, 서명 키.
