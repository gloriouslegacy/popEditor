# app/src-tauri/src/assets — 첨부 가져오기 (F5)
역할: 첨부 형식(이미지 PNG/JPG/SVG·참고 PDF/.ai) 판별·크기 검사·정리·tmp 보관·PDF 첫 페이지 그리기가 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§6 임시분 · docs/design/design-format.md F4 · docs/design/render.md R6 · baseline D4(Importer, V2) · 명세 F5·공통 SVG 정리

공개 진입점: 명령 `assets_import`(raw 본문 + `x-file-name` 헤더)·`assets_clear_tmp` · `TmpAssets`(boot manage, 키 → {name,mime,w,h} 메모리 맵, `get` 은 jobs 가 읽음) · 예외로 `pub` `pdf_child_main`(lib.rs 재수출, `main` 첫 줄이 부름)

의존
- 들어오는 것: boot·jobs·main(숨은 PDF 그리기 모드)
- 나가는 것: storage(`put_asset`·tmp)·platform(`prepare_child`·`kill_tree`·`limit_own_memory`·`pdfium_library_name`)·popeditor-core(asset_key·`limits::get()`)·popeditor-render(svg_clean)·hayro·pdfium-render(동적 로드만)
- 금지: presets·projects·templates·jobs·ai 참조, 경로 인자로 파일 읽기(바이트는 raw invoke 본문만)

| 파일 | 역할 |
|---|---|
| mod.rs · import_tests.rs | 명령·`Importer` 트레이트·tmp 메타 맵(안전 상한 50 — 아직 코드 상수, 새 키만 셈, 같은 키는 첫 이름 유지)·변환 동시 1건(Mutex, 메타 락과 별개)·이름의 제어·서식 문자 `?`·E_ 매핑 |
| image.rs · image_tests.rs | PNG/JPG 매직·헤더 크기(imagesize)·SVG 정리본(엔티티 선언 거부, 크기는 width/height → 안 되면 viewBox, 둘 다 없으면 E_FILE_BROKEN) |
| pdf.rs · pdf_tests.rs | 부모: 헤더 `%PDF-` → 자기 실행 파일을 `--popeditor-pdf-draw` 로 띄워(AI 키 env 제거) stdin PDF·stdout PNG. 20초 넘기면 트리 kill, 파이프 스레드는 떼어 둠. 출력 상한(면적×4+1MiB)·PNG 재검사. 실패는 WARN 한 줄 후 참고만(key:null) |
| pdf_child.rs · pdfium.rs | 자식: 인자가 정확히 그 하나일 때만. 스스로 25초 타이머·메모리 `pdfChildMemoryMaxBytes`(못 걸면 그리지 않음) → 입력 크기 재검사 → hayro 첫 페이지(1pt=1px, 흰 바탕, 한 변 presetSizeMaxPx·면적 `pdfPageMaxAreaPx`) → 실패면 pdfium(실행 파일 옆·`../lib/popeditor/` 만, 없으면 건너뜀) → PNG. 종료 코드 0 = PNG, 65 = 못 읽음(→ E_FILE_BROKEN), 그 밖 = 참고만 |

규칙
- 크기 한계는 core `limits::get()`(원천 `app/shared/limits.json`: `attachmentImageMaxBytes` 20MB·`attachmentPdfMaxBytes` 50MB, 부모·자식 같은 임베드). 요청당 개수는 jobs 경계에서 센다. 형식 E_FILE_TYPE·크기 E_FILE_SIZE·개수 E_TOO_MANY·손상/비호환 .ai E_FILE_BROKEN — 그 파일만 거부
- SVG 는 정리본만 저장(스크립트·이벤트 속성·외부 참조 제거), `<!ENTITY` 는 E_FILE_BROKEN + 안내. PDF 원본은 저장하지 않는다
- tmp 는 앱 시작·종료(RunEvent::Exit)·생성 화면 이탈 때 비운다. 원래 파일 이름은 메타에만(경로 조립 금지)
- pdfium 바이너리는 아직 동봉하지 않음(늘 건너뜀). 출처·고정·검증과 남은 위험은 render.md R6, 단계 7 전 사용자 확인

테스트: `cargo test -p popeditor assets` — T5.3·T5.10 · 자식 정상·비정상 종료·시간 초과·자체 타이머·메모리·키 env·kill 실패·면적 · pdfium 대역(실제 라이브러리는 `--ignored pdfium_real <경로>`)
