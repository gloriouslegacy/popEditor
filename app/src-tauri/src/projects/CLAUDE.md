# app/src-tauri/src/projects — 프로젝트 저장·열기 (F10, F7 대화 기록·되돌리기)
역할: 프로젝트 폴더 배치·생성·자동 저장·목록·열기·이름 변경·삭제·최신 프리셋 재적용·대화 기록·되돌리기 흐름이 바뀔 때 수정된다(형식·refit 규칙은 core)
설계: docs/nav-drafts/s4-structure.md §1-1·§6 · docs/nav-drafts/s5-structure.md · docs/design/design-format.md F3·F4·F7 · 명세 F7·F10·F14(저장 기본 글)

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `projects_create(request, language)`·`projects_save_design`·`projects_rename`·`projects_reapply`·`projects_list`(`[{id, meta|null}]`)·`projects_open`(없음 → null)·`projects_delete`(없음 = 성공)·`projects_history`(`{chat, canUndo}`|null)·`projects_record_edit(id, record)`·`projects_undo`(Design|null) · `ProjectStore`(boot manage, 시작 때 `.new-*`·`.del-*` 정리)

의존
- 들어오는 것: boot
- 나가는 것: storage(원자적 쓰기·`id::fresh`·`tmp::copy_asset`)·popeditor-core(ProjectMeta·Design·history·validate·refit·validate_file_safe_name)·limits·error(`Lang::from_arg`·`text_in`)
- 금지: presets·jobs·assets·templates 참조(프리셋 복사본·시안·첨부 메타는 화면이 넘기고 core 로 다시 검증)

| 파일 | 역할 |
|---|---|
| mod.rs · commands.rs · commands_tests.rs | 상태·재수출 / 명령 경계(spawn_blocking, 종단 로그 한 줄, 패닉 → E_IPC, 없는 id → null)·공용 도우미 |
| create.rs | 생성 규칙: 첫 줄 `language` 검사(ko·en 밖 → E_FORMAT field `language`, 폴더 만들기 전)·`CreateRequest`·`Attachment`·사전 검사·로고 키·기본 이름(프롬프트 앞 20자, 비면 `L_DEFAULT_PROJECT` 의 만든 때 언어 — 이후 언어를 바꿔도 그대로) |
| manage.rs · manage_tests.rs | list·open·delete 명령(열 때 복구·삭제 경합·링크 폴더) |
| store.rs · store_tests.rs | `projects/<id>/{project.json, design.json, chat.json, undo.json, assets/}` 읽기·쓰기·목록·손상 격리·삭제 |
| store_fs.rs | 일반 파일만(symlink_metadata) `take(max+1)` 읽기, 실패 로그는 분류만(여러 개면 `summarize` 꼬리 `+N more`, 영문) · `write_json(max)` 넘으면 E_FILE_SIZE · id 형식(소문자 hex 16) |
| history.rs · history_tests.rs | chat·undo 저장소: 읽을 때 정규화·잘못된 항목 WARN 후 버림, 500줄 상한, 쓰기 함수는 `&MutexGuard` 인자 |
| edit.rs · edit_tests.rs | `projects_history`·`record_edit`(평평한 태그 `{result:"ok"|"failed"|"notApplied", user, provider:{id,name}, …}`, provider id `[a-z0-9-]{1,32}`)·`undo`(없거나 깨짐 E_FORMAT) |

규칙
- id 는 형식 검사 뒤에만 경로 조립. 링크인 폴더는 목록·열기에서 제외. 형식 밖 id 는 로그에 남기지 않음
- 쓰기 순서: 생성 = `.new-<id>/` 에 자산 → design → project → rename / 수정 기록 = undo → design → chat → project / 재적용 = design → project, undo 지움
- 쓰기 전 바이트 상한 limits `designFileMaxBytes`·`chatFileMaxBytes`(넘으면 E_FILE_SIZE). 이름 1~60 + `validate_file_safe_name`, 같은 이름 허용
- 목록: project.json 만 읽음, updatedAt 최신 순, 손상은 맨 뒤 `meta:null`(삭제만). 자동 저장 실패 E_SAVE. 삭제는 `.del-<id>` rename 뒤 지우기
- 운영 코드에 한글 리터럴을 두지 않는다(기본 글은 카탈로그 키 + language, 로그 글도 영문 권장 — `app/src/test/hangulLiterals.test.ts` 가 막음, F14 T14.9)

테스트: `cargo test -p popeditor projects` — T10.1~T10.6·T3.6·T7.2·T7.11(백엔드)·열 때 복구·삭제 경합·T14.8(language 거부)·T14.10(빈 프롬프트 이름 두 언어)
