# 세션 메모 (갱신 2026-12-05 · 단계 4 백엔드 진행 중, git log -1 참조, origin 은 e9fe42c 까지 푸시됨 — 이후 커밋 미푸시)
## 끝낸 것 (최근)
- 단계 4 구조안 docs/nav-drafts/s4-structure.md(발주 H1~H34, §9 표·의존). 사용자 확정 4건(진행 표시 경과 초+막대·읽기 전용 편집 화면에서 내 템플릿 저장·10종 앱 갤러리 승인·60초 측정 이 머신 claude 5회)은 spec F4·F5·F6
- 메인 결정: N안 한 번 호출·180초 시도마다·직접 선택 5% 겹침 그대로·안전 여백 배지 role background 제외(spec F5)·jobs→settings 읽기(baseline D3)·품은 형식 v·path d refit 비율(design-format F6)·분류 문구(ai-cli.md 끝 절)
- 커밋(검토 통과): H1 core Template·ProjectMeta · H9 storage tmp·id · H6·H7 ai 취소·실행 계약·분류 · H2·H3 시안 검증·경고·refit · H8 ai run+ErrorCode 9개 · H13 jobs select·pick · H17 projects store
- 검사(마지막): cargo fmt·clippy 0·test 356 passed · npm typecheck·lint·test 398 passed
## 열린 것 (낮음 결함·후속)
- H8: `알 수 없는 오류` 코드 상수(run.rs:19, 카탈로그 키 결정) · API 키 방식 키 없음도 E_KEY · run 반환 뒤 jobs 가 취소 플래그 재확인 · RunInput 첨부 source 는 tmp 자산만(H15·H16)
- H17: 읽기 상한 상수(1MiB·4MiB) limits.json 이전 여부 · list 의 is_dir 링크 추적 · 삭제 중간 실패 시 반쯤 남음 · rename 이름 검증·clean_staging boot 호출·expect(dead_code) 정리는 H18
- H13: retry_key 는 keySupported 를 호출자 has_key 로 보장 · Cause→ErrorCode 이전 · refit.rs 의 Limits 중복(DesignLimits pub(crate) 로 정리)
- provider.rs RunRequest·SCHEMA_FILE 의 allow(dead_code) 정리, ai/CLAUDE.md exec 행에 run 출력 1MiB 추가
- 단계 7 확인 추가분: ai-cli.md 끝 절 + detail 절대 경로 가림·작업 폴더 0700·정션
- /tmp tmpfs 9.5G — 서브가 HEAD 사본 빌드를 만들지 않게 발주 Note. 휴지통 ~/.local/share/Trash 에 h9_base·wincheck(비워도 됨), ~/.cache/h2scratch(68K) 지워도 됨
## 다음에
- H4 core ai_wire·from_ai → H5 brand·conform(+template from_design·fit_to) → H12 templates(10종 초안) → H14 prompt → H15 generate → H16 jobs 명령·Channel → H18 projects 명령 → H10 PDF 스파이크·H11 assets → H19·H20 → 화면 H21~H32 → H33 10종 승인 → H34 측정
- 화면 착수 전 canvas·features/generate·projects·editor 안내 파일 작성. 푸시는 사용자 승인 후
