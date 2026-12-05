# app/src-tauri/src/projects — 프로젝트 저장·열기 (F10)
역할: 프로젝트 폴더 배치·생성·자동 저장·목록·이름 변경·삭제·최신 프리셋 재적용 흐름이 바뀔 때 수정된다(형식·refit 규칙은 core)
설계: docs/nav-drafts/s4-structure.md §1-1·§6 · docs/design/design-format.md F3·F4 · 명세 F10

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `projects_list`·`projects_open`·`projects_create`·`projects_save_design`·`projects_rename`·`projects_delete`·`projects_reapply` · `ProjectStore`(boot manage)

의존
- 들어오는 것: boot
- 나가는 것: storage(원자적 쓰기·`id::fresh("projects", …)`·tmp `copy_asset`)·popeditor-core(ProjectMeta·Design·validate·refit·validate_file_safe_name)
- 금지: presets·jobs·assets·templates 참조(프리셋 복사본·시안·첨부 메타는 화면이 넘기고 core 로 다시 검증)

| 파일 | 역할 |
|---|---|
| mod.rs · commands.rs | 상태·재수출 / 명령 경계(입력 사전 검사·core 오류 → AppError) |
| store.rs · store_tests.rs | `projects/<id>/{project.json, design.json, assets/}` 읽기·쓰기·목록·손상 격리·삭제 |

규칙
- 생성: `.new-<id>/` 에 자산 복사 → design.json → project.json → 폴더 rename. `.` 으로 시작하는 폴더는 목록에서 무시, 시작 때 정리
- 이름 기본값 = 프롬프트 앞 20자(trim, 금지·제어 문자 `_`, 비면 "새 프로젝트"). 이름 1~60 + `validate_file_safe_name`(E_REQUIRED·E_FILENAME). 같은 이름 허용(내부 ID 로 구분)
- 목록은 project.json 만 읽음. 읽기 실패·새 v·id 불일치 → broken(열기 불가, 삭제만), 다른 프로젝트는 정상
- 자동 저장 = design.json 원자적 쓰기 → project.json updatedAt. 묶기·30초 재시도는 화면. 실패 E_SAVE
- 재적용: refit → design.json 먼저, project.json 나중. 열 때 canvas ≠ preset 이면 WARN 후 refit 으로 맞춰 다시 쓴다. 삭제는 그 폴더만(내보낸 파일 무관)

테스트: `cargo test -p popeditor projects` — T10.1(저장 경로)·T10.3 손상 격리·T10.4 같은 이름·T10.5 삭제·T10.6 재적용·T3.6 프리셋 복사본 불변
