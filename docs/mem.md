# 세션 메모 (갱신 2026-12-09 22:55 · 단계 5 구현 중, 사용량 한도로 일시 정지 — 23:30 자동 재개)
## 끝낸 것 (최근, 모두 검토 통과·푸시)
- 단계 5 설계: nav-drafts/s5-structure.md(P1~P29+P2a·P2b, §4-1 테스트 매핑) · design-format.md "F7 대화 기록·되돌리기·이미지 설명" 절(사용자 승인) · spec F7·F8 보강
- P1 limits 키 5개 · P18 domain safeArea.ts · P2a core `aiNote` · P17 useAutosave 세대 번호·`run(action)` · P14 canvas `useFontDeps`·`data-el`
## 다음 (재개 때 여기서)
- Rust 는 한 번에 하나: P2(core history.rs) → P2b(aiNote 300자 검증 + projects_save_design 직접 호출) → P3 → P4·P5 → P6 → P7 → P8 → P9 → P10 → P11 → P12
- TS 병렬: P15(useLayoutDeps 복사본 삭제 → canvas useFontDeps, 부르는 쪽 list 를 `asAppError(e,"fonts_list",scope)` 로 감쌈) → P16(editor 사전 분할) → P19~P22 · P13(P10·P12 뒤) · P23~P26 · P27 실측은 사용자 승인 · P28·P29 썸네일
- P26 주의: `run` 을 겹쳐 부르지 않게 직렬화(P17 검토 지적)
- 안내 파일 갱신 몰아서(메인 Write): domain(safeAreaViolations·isInSafeArea, safeArea.test.ts) · canvas(fontDeps.ts·useFontDeps·FontSource·data-el) · editor(useAutosave = 함수+run, 세대 번호) · core(aiNote·limits 새 키)
- 사소: domain.test.ts 머리 주석 옛 출처 · from_ai.rs 478줄(P4 에서 테스트 분리)
## 열린 것
- [모름] Tauri 웹뷰 끌어 놓기·popasset · libfuse2 · KWallet · hayro 품질 · codex·agy 수정 응답 형식
- 사용자: Mac 원격, 리눅스 GUI 못 봄 → 화면 확인은 그림(SendUserFile)
