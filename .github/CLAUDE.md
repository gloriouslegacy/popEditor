# .github — CI·릴리스 워크플로

역할: Windows 러너에서 검사·설치 파일 빌드·스모크·artifact(ci.yml), 1단계 완료 때 v0.1.0 릴리스(release.yml).
설계: docs/design/release.md R7~R10

공개 진입점
- `workflows/ci.yml` — pull_request·push main·workflow_dispatch, job `windows`(windows-2022)
- `workflows/release.yml` — 도입 조건: F1~F11 완료 + 사용자 승인. tag `v*`

규칙
- 러너 `windows-2022` 고정, `shell: pwsh`, 작업 폴더 `app`·`app/src-tauri`
- 순서: npm ci → typecheck → lint → test → cargo fmt → clippy → cargo test → tauri build(서명 secret env) → smoke.ps1 → artifact
- secret 이름: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — 로그에 출력 금지
- 권한: ci `contents: read`, release `contents: write`(job 단위)
- 릴리스는 초안 → 스모크 → `gh release edit --draft=false --latest`. 태그·버전 불일치는 첫 단계에서 실패
- v0.1.0 전에는 태그·릴리스를 만들지 않는다(artifact 만, 14일)
- 실패 시 스모크 표식·앱 로그를 artifact 로 올린다
- `--locked` 쓰지 않음. 액션은 메이저 태그(@v4 등)로 고정

테스트: 푸시 후 Actions 결과 확인(로컬 실행 수단 없음)
