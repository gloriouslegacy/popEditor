# app/src-tauri/crates/render — 레이아웃·그리기 (popeditor-render)
역할: 줄바꿈·글꼴 대체·그리기 목록·PNG/JPG 래스터·PDF 생성 방식이 바뀔 때 수정된다
공개 진입점: `font_info(bytes)`·`svg_clean(bytes)`(단계 2) · `layout(texts, fonts)` · `scene(design, layouts, images)` · `raster::render_rows`/`render_tile` · `pdf::write`(단계 4~6 에 추가)
의존: 들어오는 것 app 크레이트 fonts·presets·assets(svg_clean)·export(+ 명령 `fonts_layout`) · 나가는 것 popeditor-core, 셰이핑·래스터·PDF 크레이트 · 금지: tauri·std::fs·시스템 폰트 조회·시계
| 파일 | 역할 |
|---|---|
| font_info.rs | 패밀리·굵기·기울임·fsType(포함 허용/윤곽선) 파싱 |
| svg_clean.rs | 업로드 SVG 정리(스크립트·이벤트 속성·외부 참조 제거, Q4) — presets·assets 공용 |
| layout.rs | 줄 나눔 후보(한글 keep-all)·셰이핑·줄별 기준선·대체 런 |
| scene.rs | Design+레이아웃 → 그리기 목록(경로·이미지·글리프 런) |
| raster.rs | 그리기 목록 → tiny-skia(띠·타일 단위) |
| pdf.rs | 그리기 목록 → krilla, 제한 폰트는 윤곽선 |
테스트: `cargo test -p popeditor-render` — 줄바꿈 골든(`tests/fixtures/`)·PNG/PDF 하니스
규칙: 입력은 바이트·구조체만(파일 경로를 받지 않음). 폰트 대체 순서 요소 폰트 → Pretendard → Noto Sans KR → .notdef, OS 폰트 금지
규칙: 줄바꿈 규칙(render.md R2)을 바꾸면 저장된 시안의 모양이 바뀐다 — ADR 새 절 먼저
ADR: docs/design/render.md · docs/design/design-format.md
