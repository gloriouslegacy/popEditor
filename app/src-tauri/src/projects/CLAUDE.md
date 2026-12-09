# app/src-tauri/src/projects — 프로젝트 저장·열기 (F10)
역할: 프로젝트 폴더 배치·생성·자동 저장·목록·열기·이름 변경·삭제·최신 프리셋 재적용 흐름이 바뀔 때 수정된다(형식·refit 규칙은 core)
설계: docs/nav-drafts/s4-structure.md §1-1·§6·165행 · docs/design/design-format.md F3·F4 · 명세 F10 · 분할 docs/nav-drafts/s4-review.md §4 S1

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `projects_create`·`projects_save_design`·`projects_rename`·`projects_reapply`·`projects_list`(`[{id, meta|null}]`)·`projects_open`(없음 → null)·`projects_delete`(없음 = 성공) · `ProjectStore`(boot manage, 시작 때 `.new-*`·`.del-*` 정리)

의존
- 들어오는 것: boot
- 나가는 것: storage(원자적 쓰기·`id::fresh("projects", …)`·`tmp::copy_asset`)·popeditor-core(ProjectMeta·Design·validate·refit·validate_file_safe_name)
- 금지: presets·jobs·assets·templates 참조(프리셋 복사본·시안·첨부 메타는 화면이 넘기고 core 로 다시 검증)

| 파일 | 역할 |
|---|---|
| mod.rs · commands.rs · commands_tests.rs | 상태·재수출 / 명령 경계(async + spawn_blocking `blocking`, 종단 로그 한 줄, 패닉 → E_IPC, 없는 id → null)·공용 도우미(프리셋 검사·형식 오류·상한 읽기, `pub(super)`) |
| create.rs | 생성 규칙: `CreateRequest`·`Attachment`·사전 검사·로고 키·기본 이름 → `pub(super) fn create`(projects_create 가 부름) |
| manage.rs · manage_tests.rs | list·open·delete 명령(T10.3~5, 열 때 복구·삭제 경합·링크 폴더 테스트) |
| store.rs · store_tests.rs | `projects/<id>/{project.json, design.json, assets/}` 읽기·쓰기·목록·손상 격리·삭제. `save_design(…, edit)` 은 락 안 쓰기 전 meta 수정, `open_and_repair` 는 불일치면 락 안에서 다시 읽고 refit |
| store_fs.rs | 입출력 도우미: 일반 파일만 `take(max+1)` 읽기(meta 1MiB·design 4MiB)·링크 아닌 폴더 판정·id 형식(소문자 hex 16)·상대 경로·손상 요약(항목 200자·20개) |

규칙
- id 는 형식 검사 뒤에만 경로 조립. 링크인 프로젝트 폴더는 목록·열기에서 제외. 실패는 자리 로그 없이 원인 실음(손상은 fault), 형식 밖 id 는 로그에 남기지 않음
- 생성: 시안의 이미지 src 는 첨부 키 또는 프리셋 로고 키만. `.new-<id>/` 에 자산 복사(첨부는 tmp/assets, 로고는 presets/assets, 일반 파일만) → design.json → project.json → 폴더 rename. 로고는 아직 assets 맵에 없음(shortcut)
- 이름 기본값 = 프롬프트 앞 20자(trim, 금지·제어 문자 `_`, 쓸 수 없으면 "새 프로젝트"). 이름 1~60 + `validate_file_safe_name`(E_REQUIRED·E_RANGE·E_FILENAME). 같은 이름 허용(내부 ID 로 구분)
- 목록: project.json 만 읽음, updatedAt 실제 시각 최신 순, 손상(읽기 실패·새 v·id 불일치)은 맨 뒤 id 순 `meta:null`(열기 불가, 삭제만). 읽는 중 사라진 폴더는 건너뜀/열기 null
- 자동 저장 = 그 프로젝트의 프리셋 복사본으로 검증 → design.json 원자적 쓰기 → project.json updatedAt. 묶기·30초 재시도는 화면. 실패 E_SAVE
- 재적용: 같은 원본 프리셋 id 확인 → refit → 검증 → design.json 먼저, project.json 나중. 열 때 canvas ≠ preset(중단 복구)이면 WARN → refit → 검증 → design.json 만 다시 씀(updatedAt 유지), 실패는 열기 실패. 열 때 범위 검사(validate_design)는 안 함
- 삭제: `.del-<id>` 로 rename(목록에서 먼저 빠짐) → 지우기, 지우기 실패는 WARN 후 다음 시작 때 정리. 그 폴더만(내보낸 파일 무관), 종단 로그 필수

테스트: `cargo test -p popeditor projects` — T10.1(저장 경로)·T10.2 E_SAVE·T10.3 손상 격리·T10.4 같은 이름·T10.5 삭제·T10.6 재적용·T3.6 프리셋 복사본 불변·열 때 복구·삭제 경합
