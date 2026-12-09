# 세션 메모 (갱신 2026-12-10 · 단계 5 마무리 중)
## 끝낸 것 (검토 통과·푸시, 최신 5862256)
- 단계 5 P1~P26·P28·P29 + P30(jobs_edit choice)·P31(입력칸 모델 칩)·P32(예시 요청·칩 정리). F8 완료, F10 썸네일 완료
- 편집기 배치 변경: 왼쪽 전체 AI 대화, 오른쪽 요소 목록+속성(2026-12-10 사용자 확정, ui.md·F7 화면 줄)
- 결정(2026-12-10): 모델 칩 이번 요청만·ID 그대로 표시 · 예시 요청 4개 · 확대·축소 v0.1.0 제외 · 단계 5.5 = 참고 앱 AI '연결 방식' 전부 채용(구독 카드·CLI 로그인 버튼·ChatGPT OAuth·API 키 직접·OpenRouter 무료), 예외 = 키링만·유료 동의 장치 없음·우회 플래그 없음, 로컬 AI·엔드포인트·이미지·검색·스킬 안 함
## 진행 중
- P27 실제 claude CLI 대화 수정 5회 실측(사용자 승인) → 30초 이하면 F7 완료·로드맵 단계 5 완료
## 다음 (단계 5 끝)
- architect 단계 끝 구조 점검 · 안내 파일 Write: app/src-tauri(명령 목록에 jobs_edit·projects_history/record_edit/undo), jobs, projects(Rust), core, ai, domain, canvas, editor(ChatColumn·EditConfirm·ModelChip·useEditJob·summary·undo/chip/editJob 테스트·3단 배치), generate(공개: FailPanel·ProviderField·ModelEffortField), home, projects(TS), ipc(jobs.edit·projects history/recordEdit/undo)
- documenter: design-format F5④ apply_ops 시그니처 · F7-4 record_edit 평평한 모양·undo 는 Design 반환 · s5-structure §3 낡음 · ai-cli.md env 지우기 목록(17개)
- 사소: ReapplyDialog null → run 안 실패로 던지기 · Modal z-index(선택 테두리 비침) · 덮어쓰기 확인 중 경과 초 멈춤 · 안전 여백 배지 겹침 · E_FILE_SIZE 문구 내부 경로 · store design.json 4MiB 경계 테스트 · edit_tests 494줄 · KNOWN_KEY_ENVS 이름 · domain.test 머리 주석 · props.test 이름 · lib.rs "F1~F6" 주석 · generate/editor providerError 중복
## 열린 것
- [모름] Tauri 웹뷰 끌어 놓기·popasset · libfuse2 · KWallet · hayro 품질 · codex·agy 수정 응답 형식
- 사용자: Mac 원격, 리눅스 GUI 못 봄 → 화면 확인은 그림(SendUserFile)
