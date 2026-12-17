# app/src-tauri/src/assets — 첨부 가져오기 (F5)
역할: 첨부 형식(이미지 PNG/JPG/SVG·참고 PDF/.ai) 판별·크기 검사·정리·tmp 보관·PDF 첫 페이지 그리기·클립보드 첨부가 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§6 임시분 · docs/design/design-format.md F4 · docs/design/render.md R6 · baseline D4(Importer, V2) · 명세 F5(클립보드 첨부 109~110행)·공통 SVG 정리 · F14(오류 params 는 키·숫자만, 저장 기본 글) · docs/spec/v020.md F19(첨부 복사·목록 수명) · docs/nav-drafts/s8-structure.md §3

공개 진입점: 명령 `assets_import`(raw 본문 + `x-file-name` 헤더)·`assets_paste(remaining 0~10, nextIndex ≥1, language ko|en)`(바이트·경로 인자 없이 백엔드가 OS 클립보드를 읽음 → `Pasted{added, errors, empty, nextIndex}`, language 밖이면 다른 검사·읽기 전에 E_FORMAT field `language`)·`assets_clear_tmp`(F19 화면 전환 뒤 삭제 예정)·`assets_retain_tmp(keep)`(≤50, asset 키 꼴 밖이면 E_FORMAT field `keep`, 검사 실패면 0건 삭제) · `TmpAssets`(boot manage, 키 → {name,mime,w,h} 메모리 맵, `get` 은 jobs·export 가 읽음, `retain(keep)`) · 예외로 `pub` `pdf_child_main`(lib.rs 재수출, `main` 첫 줄이 부름)

의존
- 들어오는 것: boot·jobs·main(숨은 PDF 그리기 모드)·export(`TmpAssets::get` 만 — 인쇄 그림 지우기 전 첨부 키 확인)
- 나가는 것: storage(`put_asset`·tmp·`remove_tmp_asset`)·platform(`prepare_child`·`kill_tree`·`limit_own_memory`·`pdfium_library_name`)·popeditor-core(asset_key·`limits::get()`)·popeditor-render(svg_clean)·hayro·pdfium-render(동적 로드만)·arboard 3.7(클립보드, Windows 의존 BSL-1.0 사용자 확정)·png·jpeg-encoder·error(`Lang::from_arg`·`text_in`)·redact(`SECRET_ENVS`)
- 금지: presets·projects·templates·jobs·ai·export 참조, 화면 인자로 받은 경로로 파일 읽기(바이트는 raw invoke 본문만 — 예외는 OS 클립보드가 준 파일 목록뿐)

| 파일 | 역할 |
|---|---|
| mod.rs · import_tests.rs · retain_tests.rs | `Importer` 트레이트·tmp 메타 맵(안전 상한 50 — 아직 코드 상수, 새 키만 셈, 같은 키는 첫 이름 유지)·변환 동시 1건(Mutex, 메타 락과 별개 — 락 순서 convert → 메타, clear·retain 은 메타 락만 쥔 채 파일까지 지움)·업로드 헤더·본문 읽기(`upload_args`)·이름의 제어·서식 문자 `?`·E_ 매핑·작은 오류 함수(size·type·broken·too_many·format). 명령은 commands.rs 를 `pub(crate) use` 로 다시 내보냄 / T19.5 retain(keep 밖만·인쇄 그림 그대로·검사 실패 0건·다시 가져오기 경합) |
| commands.rs | 명령 `assets_import`·`assets_paste`·`assets_clear_tmp`·`assets_retain_tmp`·블로킹 실행(join 패닉 = E_IPC)·종단 한 줄 로그(`finish`, retain 은 개수만) |
| clipboard.rs · clipboard_tests.rs | 클립보드 첨부(345줄 — 더할 땐 mod.rs(여유 있음)로 옮김): 읽기는 별도 스레드 + `clipboardReadTimeoutSecs` → 넘으면 E_CLIPBOARD_READ, 동시 1건(남은 읽기 스레드가 끝날 때까지 두 번째도 E_CLIPBOARD_READ). 파일 목록 먼저 — 확장자 먼저(열지 않고 E_FILE_TYPE)·상대·`\\`·`//`(UNC·장치)·링크·폴더·장치 거부·50MB+1 까지 읽어 `import` 재사용·결과 줄 `attachmentsMax`×3 상한·자리 차면 E_TOO_MANY 한 번(field = 키 `L_FIELD_ATTACH`). 없으면 그림 — 픽셀 상한(E_IMAGE_PIXELS limit = 화소 수 숫자, 만 단위 표기는 화면) → PNG → 20MB 넘으면 흰 배경 JPG 90 → 그래도 넘으면 E_FILE_SIZE, 이름 `L_DEFAULT_PASTED`(`{n}`)의 language 글(ko `붙여넣은 이미지 <n>`·en `Pasted image <n>`, 실패면 n 유지). 둘 다 없으면 empty. 한계: arboard 가 그림 전체를 메모리에 올린 뒤에야 크기를 앎·Wayland 읽기 메모리 상한 없음 |
| image.rs · image_tests.rs | PNG/JPG 매직·헤더 크기(imagesize)·SVG 정리본(엔티티 선언 거부, 크기는 width/height → 안 되면 viewBox, 둘 다 없으면 E_FILE_BROKEN) |
| pdf.rs · pdf_tests.rs | 부모: 헤더 `%PDF-` → 자기 실행 파일을 `--popeditor-pdf-draw` 로 띄워(`redact::SECRET_ENVS` 17개 제거 — AI CLI 와 같은 목록) stdin PDF·stdout PNG. 20초 넘기면 트리 kill, 파이프 스레드는 떼어 둠. 출력 상한(면적×4+1MiB)·PNG 재검사. 실패는 WARN 한 줄 후 참고만(key:null) |
| pdf_child.rs · pdfium.rs | 자식: 인자가 정확히 그 하나일 때만. 스스로 25초 타이머·메모리 `pdfChildMemoryMaxBytes`(못 걸면 그리지 않음) → 입력 크기 재검사 → hayro 첫 페이지(1pt=1px, 흰 바탕, 한 변 presetSizeMaxPx·면적 `pdfPageMaxAreaPx`) → 실패면 pdfium(실행 파일 옆·`../lib/popeditor/` 만, 없으면 건너뜀) → PNG. 종료 코드 0 = PNG, 65 = 못 읽음(→ E_FILE_BROKEN), 그 밖 = 참고만 |

규칙
- 크기 한계는 core `limits::get()`(원천 `app/shared/limits.json`: `attachmentImageMaxBytes` 20MB·`attachmentPdfMaxBytes` 50MB·`attachmentImageMaxPixels`·`clipboardReadTimeoutSecs`, 부모·자식 같은 임베드). 요청당 개수는 jobs 경계에서 센다(클립보드는 화면이 준 remaining). 형식 E_FILE_TYPE·크기 E_FILE_SIZE·픽셀 E_IMAGE_PIXELS·개수 E_TOO_MANY·손상/비호환 .ai E_FILE_BROKEN — 그 파일만 거부
- 오류 params 에 화면용 한국어 글을 넣지 않는다(문구 키·숫자·파일 이름만, T14.5)
- SVG 는 정리본만 저장(스크립트·이벤트 속성·외부 참조 제거), `<!ENTITY` 는 E_FILE_BROKEN + 안내. PDF 원본은 저장하지 않는다. 클립보드의 SVG 그림 데이터는 받지 않음(empty)
- tmp 는 앱 시작·종료(RunEvent::Exit)에 비우고, 화면은 시안 목록이 쓰는 키만 남김(`assets_retain_tmp`, F19 — 출력 인쇄 그림은 메타 맵 밖이라 그대로). 원래 파일 이름은 메타에만(경로 조립 금지). 로그에 클립보드 경로·이름 금지
- pdfium 바이너리는 아직 동봉하지 않음(늘 건너뜀). 출처·고정·검증과 남은 위험은 render.md R6, 단계 7 전 사용자 확인
- 남은 일: 링크 판정 뒤 열기 사이 경합(O_NOFOLLOW 는 platform 에서), 확장자 판정이 mod.rs `import` 와 clipboard.rs 두 곳

테스트: `cargo test -p popeditor assets` — T5.3·T5.10·T5.14(클립보드 가짜 읽기)·T14.5(오류 params 한글 0)·T14.8(language 거부, 읽기 0)·T14.10(붙여넣은 이름 두 언어)·T19.5(retain) · 자식 정상·비정상 종료·시간 초과·자체 타이머·메모리·키 env 17개 전부·kill 실패·면적 · pdfium 대역(실제 라이브러리는 `--ignored pdfium_real <경로>`) · 실제 OS 클립보드 `--ignored clipboard_real --nocapture`(데스크톱 세션에서 복사 후)
