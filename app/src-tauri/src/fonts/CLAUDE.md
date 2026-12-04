# app/src-tauri/src/fonts — 폰트 목록·업로드 (F11)
역할: 내장·업로드 폰트 목록 규칙, 업로드 검증, 폰트 바이트 캐시가 바뀔 때 수정된다
설계: docs/design/render.md R3·R5 · docs/design/design-format.md F3·F4 · 명세 F11

공개 진입점: 명령 `fonts_list` · `fonts_upload` · `fonts_delete` · `fonts_layout`(단계 4, render::layout 호출) · crate 안 `pub(crate) fn bytes(family, weight)`·`catalog()`(render·export 용)

의존
- 들어오는 것: boot(명령 등록)·export·jobs(레이아웃용 폰트 목록, 단계 4)
- 나가는 것: storage(put_asset·JSON)·popeditor-core(FontRef)·popeditor-render(font_info)
- 금지: 다른 기능 모듈 직접 참조

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·공개 항목 |
| builtin.rs | 내장 폰트 `include_bytes!`(resources/fonts) 목록 |
| store.rs | `fonts/index.json`·업로드 파일 저장·삭제 |
| cache.rs | 폰트 바이트 메모리 캐시(업로드·삭제 때 무효화) |

규칙
- 업로드 TTF/OTF 30MB 이하, 키는 sha256. 패밀리 이름은 폰트 파일 name 테이블에서(파일 이름 아님)
- 폰트 파일 경로를 화면으로 보내지 않는다 — 화면은 `popasset://builtin-fonts/<파일>`·`popasset://fonts/<키>` 만
- render 오류 매핑: FontError → E_FILE_BROKEN, 확장자·형식 위반 → E_FILE_TYPE, 크기 → E_FILE_SIZE

테스트: `cargo test fonts` — 형식 위반(.woff)·손상·내장 이름 충돌 E_READONLY·같은 패밀리·굵기 덮어쓰기 확인
