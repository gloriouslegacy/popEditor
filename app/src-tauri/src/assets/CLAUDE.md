# app/src-tauri/src/assets — 첨부 가져오기 (F5)
역할: 첨부 형식(이미지 PNG/JPG/SVG·참고 PDF/.ai) 판별·크기 검사·정리·tmp 보관이 바뀔 때 수정된다
설계: docs/nav-drafts/s4-structure.md §1-1·§6 임시분 · docs/design/design-format.md F4 · baseline D4(Importer, V2) · 명세 F5·공통 SVG 정리

공개 진입점(`mod.rs` 의 pub(crate)만): 명령 `assets_import`(raw 본문)·`assets_clear_tmp` · `TmpAssets`(boot manage, 키 → {name,mime,w,h} 메모리 맵, jobs 가 읽음)

의존
- 들어오는 것: boot·jobs
- 나가는 것: storage(`put_asset`·tmp)·popeditor-core(asset_key)·popeditor-render(svg_clean)
- 금지: presets·projects·templates·jobs 참조, 경로 인자로 파일 읽기(바이트는 raw invoke 본문만)

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·`Importer` 트레이트·tmp 메타 맵·E_ 매핑 |
| image.rs | PNG/JPG 헤더 크기(imagesize)·SVG 정리본(엔티티 선언 거부) |
| pdf.rs | PDF·PDF 호환 .ai(헤더 `%PDF-`) 판별. 첫 페이지 → 배경 PNG 는 스파이크 결정 뒤 |

규칙
- 이미지 20MB·참고 PDF/.ai 50MB·최대 10개는 `app/shared/limits.json` 에서. 형식 E_FILE_TYPE·크기 E_FILE_SIZE·개수 E_TOO_MANY·손상/비호환 .ai E_FILE_BROKEN — 그 파일만 거부
- SVG 는 정리본만 저장(스크립트·이벤트 속성·외부 참조 제거), `<!ENTITY` 는 E_FILE_BROKEN + 안내
- tmp 는 앱 시작·종료·생성 화면 이탈 때 비운다. 원래 파일 이름은 메타에만(경로 조립 금지)

테스트: `cargo test -p popeditor assets` — T5.3 형식·크기·개수 · T5.10 SVG 스크립트 제거
