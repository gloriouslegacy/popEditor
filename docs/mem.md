# 세션 메모 (갱신 2026-12-17 · 커밋 46296fa 기준 · v0.3.0 1차 묶음 끝)
## 끝낸 것
- v0.2.0 공개(태그 v0.2.0, release 49987809567 성공, 자산 6개)
- v0.3.0 명세 `docs/spec/v030.md` F23~F29 확정 · 구조안 `docs/nav-drafts/s9-structure.md`(발주 34건, §9 표) · 로드맵 단계 9·보류(폰트 미리 보기·Mac)·후속(시안 다양성: 템플릿 보강/템플릿 없이/사용자 템플릿 등록)
- 1차 묶음 10건 수용·커밋 46296fa(K0·I0·L0·SL0·Z1·A1·P1·N1·G1·E0) — npm test 2342·test:scripts 83·typecheck·lint 0·cargo test 통과
## 다음 발주 (s9 §9 표 순서)
- 바로 가능: W0 documenter · N3 · SL1 · G2(dlopen2 LICENSE 받아 커밋) · P2 · N2 · N4 · E1 → 그 뒤 Z2(앞 SL1)·Z3~Z5·A2·A3·P3·N5·G3~G6(release.yml verify)·R1·R2·E2·Z9 runner. 화면 발주 끝마다 reviewer
- 할 일 메모: E0 다시 내보내기 줄(PropsPanel → FontFields)은 Z2·A2 때 import 경로 바꿔 지움 · A1 field `design` vs 규칙 L_FIELD_* → projects check_design 과 함께 L_FIELD_DESIGN 으로 맞추는 작은 발주
- 안내 파일 갱신 대기(메인): ui(Icon 30)·core(limits 245줄·noticesMaxBytes)·shell(FrameStatus·72줄)·editor(zoomRules 상수 예외·FontFields·확대/정렬 금지 규칙 지움)·settings(aiLead)·projects(projectQuery)
- 끝나면 전체 검사 → 커밋 → v0.3.0 태그는 사용자 승인
## 메인 결정
- s9 M1~M6 수용 · zoomRules 10·200 은 파일 상수(limits 아님)
## 주의
- 사용량 5h 한도 근접 — 18:10 재개 · 루트 node_modules/·app/.vitest/ 커밋 금지 · 커밋 전 외부 앱 이름 0(scratchpad names.txt)
