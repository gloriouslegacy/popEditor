# 단계 6 사전 확인 (F9 출력) — 2026-12-16

근거 파일은 세션 스크래치(레포 밖). 구조안은 `s6-structure.md`.

## P0b 크레이트·큰 이미지 [실측, Linux release]
- 판 고정(Rust 1.92 와 맞는 최신): krilla `=0.8.2`(기본 기능 끔 + `raster-images` — 이미지 API 가 이 기능 안에만 있음) · krilla-svg `=0.8.1` · resvg `=0.47.0`(usvg 와 한 판, 기본 기능 끔 + `raster-images` — 실제 고정값, 0.50 은 채택 안 함, render/Cargo.toml) · svgtypes `=0.16.2` · tiny-skia `=0.12.0` · png `=0.18.1` · jpeg-encoder `=0.7.1`(기본 기능 끔 — 파일 쓰기는 `JfifWrite` 직접 구현)
- 전이 의존 94개, GPL·LGPL·AGPL·불명 0. 고지 필요: BSD-3(tiny-skia)·BSD-2·Zlib·Unicode-3.0·IJG(jpeg-encoder)·Apache-2.0 OR BSL-1.0. rust-version 이 1.92 를 넘는 크레이트 0(33개는 미기재 — 1.92 실제 빌드 [모름])
- 새 크레이트 15개(그중 build.rs 있는 것 slotmap 하나). krilla `raster-images` 는 gif·webp 디코더를 끌어옴(쓰지 않음, 끌 수 없음)
- 16384² 띠(1024행) 쓰기: JPG q90 67MiB·5.3초, PNG 67MiB·4.8초. 전체 한 장 그리기는 1026MiB → **띠 그리기로 감**. jpeg-encoder 는 baseline 경로(`encode_image_interleaved`)만 띠가 됨 — 허프만 최적화·progressive 금지. `fill_buffers` 는 오류를 못 돌려주므로 띠 오류는 셀에 담아 끝에 확인
- 띠 그리기와 한 장 그리기는 안티에일리어싱 반올림이 조금 다름(최대 32/255) — 골든 픽셀 시험은 같은 띠 높이로. 줄바꿈 위치(T9.8)는 레이아웃이라 영향 없음 [추정]
- krilla-svg 로 넣은 SVG 는 PDF 안 벡터로 남음 [실측]. 단 usvg·resvg 0.47 을 기본 기능째 끌어옴(fontdb·memmap2 포함) — 시스템 폰트 조회 금지는 호출부가 Options 의 fontdb 를 비워 지킴
- Linux `document_dir()`: `user-dirs.dirs` 의 `XDG_DOCUMENTS_DIR` 만 읽음, 없으면 Err(환경변수 무시), 폴더가 없어도 경로를 줌 → Err 면 `~/popEditor`, 폴더 없음 처리 필요. Windows 는 알려진 폴더 [추정]

## 메인 결정 (2026-12-16)
- 큰 JPG(구조안 Q3): 상한 없이 띠 인코딩으로 만든다 — 메모리 근거가 해소돼 사용자 질문 불필요(결과물이 같음)
- usvg 두 판: render 의 usvg·resvg 를 krilla-svg 와 같은 0.47 로 맞춘다(한 판). 0.47 에서 svg_clean 시험이 깨지면 두 판 그대로(빌드 크기만 늘어남)로 물러남
- 라이선스 고지: 위 고지 필요 목록을 정보 절 `오픈 소스` 목록에 더함(그 발주에서)

## P0a 인쇄 [실측, Linux WebKitGTK 2.52·Tauri 2.13·Xvfb, 프린터 = 파일로 인쇄]
- `window.print()` 가 GTK 인쇄 창을 엶. 창이 닫힐 때까지 JS 가 멈췄다가 이어짐(돌아온 뒤 임시 그림 정리 가능). Rust `WebviewWindow::print()` 도 열지만 다른 스레드면 바로 돌아오고 부모 창 없음 → 쓰지 않음
- `@media print` 로 그림 하나만 1장 인쇄됨(화면 글자 0). 인쇄 영역이 `position: fixed` 이고 body 높이 0 이면 `Invalid page range` 실패 → `html, body { height: 100% }`
- `@page size`·`margin` 은 무시됨 — 용지·여백은 인쇄 창 설정(기본 여백 약 6.3mm). 맞춤은 `vh` 가 아니라 % 높이 + `object-fit: contain` 이면 가로·세로·A4·100×150 모두 한 장 가운데
- 실제 크기: CSS `80mm` 가 85.3mm 로 찍힘(×1.0667, DPI 96·144 같음, 원인 [모름]) — ×0.9375 보정 [추정, 한 점만]. 여백 안쪽 왼쪽 위에서 시작
- 취소: JS·Rust 모두 오류·경고 없이 돌아옴. 프린터가 없어도 창은 뜨고 "파일로 인쇄" 만 보임(Print 단추 꺼짐) — 오류 표시 없이 사용자가 닫는 꼴
- 8000² PNG: 1.7초, PDF 안 원본 해상도, 최대 약 190MB
- [모름]: 실제 CUPS 프린터·Windows WebView2(단계 7)·Wayland 실제 데스크톱·16384px 인쇄

## 남은 [모름]
- Rust 1.92 실제 빌드·Windows 빌드(memmap2·fontdb)·Windows `document_dir`(OneDrive) — 단계 7 CI 1회 때
- 사진이 많은 시안의 PNG deflate 시간
