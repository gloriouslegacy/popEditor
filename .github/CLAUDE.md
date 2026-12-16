# .github — CI·릴리스 워크플로

역할: Windows·Linux 러너에서 검사·설치 파일 빌드·스모크·artifact(ci.yml), v0.1.0 릴리스(release.yml).
설계: docs/design/release.md R7~R10 · 단계 7 결정 docs/nav-drafts/s7-structure.md 맨 위 "결정" 절

공개 진입점
- `workflows/ci.yml` — **workflow_dispatch·workflow_call 전용**(2026-12-04 사용자 결정: CI 는 v0.1.0 직전 수동 1~2회, 실패 job 다시 돌리기는 안 셈 — 2026-12-16 사용자 확정). job `windows`(windows-2022, pwsh)·`linux`(ubuntu-24.04, bash) 나란히. 자동 트리거(push·pull_request)를 넣지 않는다
- `workflows/release.yml` — tag `v*`, ci.yml 을 workflow_call 로 재사용. 스모크 통과 뒤 바로 공개(2026-12-16 사용자 확정 U1)

규칙
- windows: npm ci → typecheck → lint → test → cargo fmt → clippy → cargo test → `tauri build -- --bundles nsis`(서명 env) → smoke.ps1 → artifact `popEditor-windows-<sha>`
- linux: apt(webkit2gtk·xvfb·dbus·jq·ibus/fcitx5 gtk3) → npm ci → `tauri build -- --bundles appimage`(서명 env) → AppImage 1개 확인 → 입력기 모듈 검사 → smoke.sh(`APPIMAGE_EXTRACT_AND_RUN=1`) → artifact `popEditor-linux-<sha>`(AppImage·sig 만). 검사 6종은 windows 에서만
- secret 이름: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — 로그·artifact 에 출력 금지, `set -x` 금지
- 호출 쪽(release.yml)은 `secrets: inherit` 대신 위 두 secret 만 명시해 넘기고, concurrency 그룹 이름은 `ci-` 로 시작하지 않는다
- 권한: ci `contents: read`, release `contents: write`(job 단위)
- 태그·버전 불일치는 첫 단계에서 실패. v0.1.0 전에는 태그·릴리스를 만들지 않는다(태그는 사용자 승인)
- 실패 시 진단 artifact 는 스모크 표식(marker-*.json)·session.log 만(앱 출력·환경 덤프 올리지 않음)
- `--locked` 쓰지 않음. `actions/*` 는 메이저 태그, 서명 secret 이 있는 job 의 서드파티 action 은 커밋 sha + `# 태그`
- AppImage 번들러가 받는 외부 도구는 고정 불가 — 위험 수용(release.md 에 기록)

테스트: 수동 실행 후 Actions 결과 확인(로컬은 YAML 파싱·`bash -n`, actionlint 있으면 정적 검사)
