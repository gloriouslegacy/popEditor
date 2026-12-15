# 단계 5.6 사전 확인 — 스킬(F15) (2026-12-15, 메인 기록)

명세 F15 가정 칸의 "사전 확인" 항목 결과. 구조안(`s56-structure.md`)이 이 문서를 근거로 쓴다.

## 1. 공개 SKILL.md 규격 [실측 — agentskills.io/specification]
- 앞머리 필수 `name`·`description`, 선택 `license`·`compatibility`(1~500자)·`metadata`·`allowed-tools`(실험적, 공백 구분 문자열)
- `name`: 1~64자, 소문자·숫자·`-` 만, `-` 로 시작·끝 불가, `--` 연속 불가, **상위 폴더 이름과 같아야 함** → F15 이름 정규식에 `--` 금지·끝 `-` 금지를 더하면 규격과 같아짐(가져올 때 '고쳐서 받기' 규칙이 이미 연속 `-` 를 하나로, 앞뒤 `-` 를 지움)
- `description`: 1~1024자 → F15 는 200자에서 자름(2026-12-15 사용자 확정). 공개 스킬 상당수가 잘릴 수 있음 [추정] — 사용자에게 알림
- `metadata`: 문자열 키 → 문자열 값 맵만. 앱 칸은 `metadata.popeditor-title`·`popeditor-when`(`auto`/`manual`)·`popeditor-where`(`generate,edit` 쉼표 문자열)·`popeditor-enabled`(`true`/`false`) 꼴을 권함(구조안에서 확정)
- 본문 권고 5000 토큰·500줄 이하. 참고 폴더 `scripts/`·`references/`·`assets/` 는 F15 에서 가져오지 않음

## 2. 깃허브 내려받기 [실측 — docs.github.com REST contents·rate limits]
- REST `GET /repos/{owner}/{repo}/contents/{path}?ref=<브랜치>`: 파일이면 `type:file`·`encoding`·`size`·`content`(1MB 이하만 본문 포함)·`download_url`. 인증 없는 한도 시간당 60회(IP 기준)
- raw 호스트(`raw.githubusercontent.com`) 주소 꼴·리다이렉트·한도는 그 문서에 없음 [모름]
- 브랜치 이름에 `/` 가 든 웹 주소를 나누는 공식 방법은 문서에 없음 [모름] — 후보: contents API 를 `ref` 후보(앞에서부터 나눈 조각)마다 시도, 또는 첫 조각만 브랜치로 보고 실패하면 E(찾을 수 없음)

## 3. 크레이트 [실측 — cargo info·cargo tree, 임시 프로젝트]
| 후보 | 버전 | 라이선스 | 메모 |
|---|---|---|---|
| zip | 9.9.0 | MIT | **이미 Cargo.lock 에 있음**(간접 의존). `default-features=false`·`deflate-flate2` 권장 — flate2·crc32fast 도 lock 에 있음 |
| saphyr | 0.4.1 | MIT OR Apache-2.0 | 크레이트가 필요할 때 후보, 주석은 다시 쓸 때 사라짐 [추정] |
| yaml-rust2 | 0.13.2 | MIT OR Apache-2.0 | 의존 약 10 |
| serde_yaml / serde_yml | — | — | 유지 중단 표시 — 쓰지 않음 |

- 권장 [추정]: YAML 은 크레이트 없이 직접 — 앞머리 `---` 사이를 줄 단위로 나눠 필요한 키(`name`·`description`·`metadata` 아래 우리 키)만 읽고 나머지 줄은 원문 그대로 보존(키 순서·주석·모르는 칸 보존이 저절로 됨). 앞머리 64KiB·별칭(`&`·`*`) 거부와도 맞음
- 확인 못 함: 각 크레이트 마지막 배포일·RustSec 권고(cargo-audit 없음)

## 4. dialog 플러그인 [실측 — P1 runner, cargo info]
- `tauri-plugin-dialog` 2.9.0(Apache-2.0 OR MIT)·`rfd` 0.18.0(MIT). 새 크레이트는 rfd·tauri-plugin-dialog·tauri-plugin-fs 3개(나머지 GTK 계열은 lock 에 있음). Linux 백엔드 기본 `gtk3`, Windows 는 COM 파일 창
- 2.9.0 은 rust-version 1.94 로 앱 `rust-version = "1.92"` 보다 높음 → **2.8.x(rust-version 1.90) 로 고정**(메인 결정 2026-12-15 — MSRV 그대로, 화면 동작 같음). `default-features = false, features = ["gtk3"]` [추정]
- Rust API `app.dialog().file()` 의 `blocking_pick_folder`·`blocking_pick_file`·`blocking_save_file` — 메인 스레드에서 부르면 막힘 → async 명령·spawn_blocking 안에서. 플러그인 등록(`init()`) 필요, Rust 호출엔 capabilities 검사 없음 [추정 — B7c 에서 실측]
- 실제 적용(B7c, 2026-12-16 사용자 확정): `tauri-plugin-dialog =2.8.4` + `default-features = false, features = ["xdg-portal"]`. 2.8.x 의 gtk3 백엔드(rfd → gtk-sys 0.18)는 앱의 gtk 0.19 와 `links = "gtk-3"` 충돌, gtk3 가 되는 2.9.0 은 MSRV 1.94. Linux 는 xdg-desktop-portal 이 있어야 창이 열림(GNOME·KDE 기본). 새 패키지 7개(dialog·fs 2.7.1(lock 고정)·rfd 0.17.2·pollster·dlib·libloading 0.8·scoped-tls, MIT·Apache·ISC). fs 플러그인은 등록하지 않음, capabilities 불변
