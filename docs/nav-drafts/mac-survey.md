# macOS(.dmg) 배포 영향 조사 (2026-12-17, 읽기 전용 조사)

상태: 참고용. 맥은 **다음 릴리스 때 검토**(2026-12-17 사용자 결정). 요구사항 C9 "Mac 빌드·CI·서명 작업 없음"(사용자 확정)은 그대로이며, 진행하려면 다시 확정받는다.
근거: 코드·설정 읽기만. macOS 에서 빌드·실행·`cargo test` 는 안 함.

## 요약
- 컴파일은 될 가능성이 높다 [추정]: macOS 는 `platform/other.rs`(Unix 공통)로 가고, Linux 전용(`linux.rs`·`linux_cred.rs`·gtk·dbus-secret-service)은 `target_os="linux"` 로 막혀 있다 [실측].
- 컴파일돼도 동작 안 하는 것 [실측]: `xdg-open` 고정(링크·폴더 열기, `other.rs:113-130`) · 키 저장소 Unsupported(API 키 연결 불가, `other.rs:194-218`) · 치명 대화상자 없음(`other.rs:9-15`) · pdfium 이름 `.so` 고정(미동봉이라 지금은 무관).
- AI CLI 를 못 찾을 수 있음 [추정]: Finder 실행 PATH 가 좁고 알려진 폴더에 `/opt/homebrew/bin`·`/usr/local/bin` 없음(`other.rs:34-46`). npm CLI 는 자식 PATH 에 node 가 없으면 실패.
- 그대로 둬도 되는 것: 식별자·데이터/로그 폴더, 내장 폰트·render, `popasset` 분기, 글꼴 스택, 오류 문구, 단일 인스턴스.

## 바꿀 것
| 영역 | 바꿀 것 | 근거 | 크기 | 필수 |
|---|---|---|---|---|
| 번들 | targets 에 `app`·`dmg`, `bundle.macOS`(최소 버전·서명·hardened runtime·entitlements) | `tauri.conf.json:45-65` | S | 필수 |
| platform | `macos.rs` 신설·cfg 선택 변경 | `platform/mod.rs:9-29` | M | 필수 |
| platform | `open_url`·`open_folder` → `/usr/bin/open` | `other.rs:113-130` | S | 필수 |
| platform | Keychain 자격 증명(`security-framework`, `security` 명령은 비밀이 argv 라 금지) | `other.rs:194-218` | M | 필수 |
| platform | `fatal_dialog` Mac 구현 · `os_language_tag` 선호 언어 읽기 | `other.rs:9-28` | S~M | 필수/선택 |
| platform | `check_output_path` PATH_MAX 1024 | `mod.rs:120-125` | S | 필수 |
| platform | PDF 자식 메모리 상한(RLIMIT_AS 효과 실측, 안 되면 다른 수단 또는 위험 수용 기록) | `other.rs:86-106` | M | 필수(보안) |
| platform | `kill_tree` BSD kill 동작 실측 | `other.rs:57-71` | S | 실측 |
| AI CLI | 알려진 폴더에 Homebrew 경로, 자식 PATH 앞붙이기 결정 | `other.rs:34-46`, `ai/discover.rs` | M | 필수 |
| 출력 | `window.print()` 가 WKWebView 에서 인쇄 창을 여는지(가장 큰 미확인) | `usePrint.ts:59` | S~L | 실측 |
| 클립보드 | arboard 파일 목록 붙여넣기·Cmd+V `paste` 이벤트 | `Cargo.toml:53`, `Attachments.tsx:176-186` | S | 실측 |
| CI | `ci.yml` macos job(universal 권장, 서명·공증 env) | `ci.yml` | M | 필수 |
| 릴리스 | `release.yml` artifact 패턴·자산 수 6→9·피드 확인 키 | `release.yml:59-147` | S | 필수 |
| 피드 | `latest-json.mjs` darwin 키·`.app.tar.gz` 이름(버전 없음) | `latest-json.mjs:10-13,68` | S | 필수 |
| 스모크 | Mac 스모크 신규(hdiutil, xvfb·`/proc` 없이) | `smoke.sh` | M | 필수 |
| 시험 | `/proc` 기반 프로세스 생존 시험 OS 공통화 | `other_tests.rs:11`, `exec_tests.rs:58` 등 | S~M | 필수 |
| 문서 | 요구사항 C9·V5, 명세 머리, release.md, F17 첫 화면("macOS 설치 파일 없음" 문구), F16 가이드 설치 절, 안내 파일 OS 목록 | `requirements/popeditor.md:44,57` 등 | S~M | 필수 |

## 사용자 할 일 (진행 시)
- Apple Developer Program(연 $99) → Developer ID Application 인증서 .p12 → GitHub secret(`APPLE_CERTIFICATE`·`APPLE_CERTIFICATE_PASSWORD`·`APPLE_SIGNING_IDENTITY`) + 공증 자격(API 키 또는 Apple ID·앱 전용 암호·팀 ID). Tauri updater 서명 키는 기존 것.
- Mac 실기기 실측: Gatekeeper·인쇄·Cmd+V·Keychain 창·CLI 3종 찾기·업데이트.

## 정할 것
1. 범위: 유지(문서만) / 코드만 대비 / 정식 배포(서명·공증)
2. 서명·공증 여부, 빌드 형태(universal·arm64 만·따로), 최소 macOS 버전, Intel 지원
3. API 키 저장소(Keychain / Mac 은 CLI 구독만)
4. CLI PATH(알려진 폴더+앞붙이기 / 로그인 셸 PATH / 경로 직접 입력 — 새 F)

## [모름]
`window.print()` WKWebView · 입력칸 밖 Cmd+V · BSD kill 프로세스 그룹 · RLIMIT_AS · agy·codex macOS 설치 경로 · Codex 토큰을 Keychain 에 둘 때 사용량 조회 영향 · arboard 파일 목록 · macOS 업데이트 파일 이름 · Intel 러너 제공 기간
