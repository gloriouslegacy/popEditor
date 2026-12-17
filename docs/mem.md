# 세션 메모 (갱신 2026-12-17 · v0.2.0 진행 중, 공개판 v0.1.2)
## 끝낸 것 (푸시됨)
- v0.2.0 명세 docs/spec/v020.md F18~F22 · F21 목업 승인(prototype/v2-*.html, 편집기 A안) · ui.md `v0.2.0 화면 배치` · F21 발주 분할 s8-structure.md §11(41건)
- c25c254: agy 바탕·강도 나눔 배선·`model_efforts`·DTO `effortsByModel` / PC 폰트 `fonts_list_pc`·`fonts_copy_pc`(TTC 떼어 내기, 훑기 상한·대기 25초) / resultStore·`retainTmp` / 문구 68키 / tokens·Icon 25개·ui/useMenuButton
- 이전 커밋: A1(Claude Sonnet·높음)·D1(`set_default` 저장 칸)·P1·P3·P4·R1
## 진행 중 (발주)
- V3 ui/AiPanel · V4 ui/PromptCard · A6 T18.6 경계 시험 · A7a ipc effortsByModel + settings/modelRules · D2 `settings_set_default` 명령
## 다음 (s8 §7·§11-2 표 순서)
- A7b(ModelPick 맞춘 강도 저장) → VM1~VM6(연결·모델 메뉴, A8·DF2 흡수) · DF1~DF8 · D3~D6b · R3~R8 · P7~P10 + FontList 삭제 발주(§7 에 빠짐) · VE·VG·VS·나머지 화면·VZ → 가이드·버전 0.2.0·릴리스(태그 승인)
## 열린 것
- HTTP 연결은 강도를 저장·검사만 하고 요청에 안 실음(기존) — 화면 작업 전 사용자에게 물음(권장: 명세대로 보냄)
- 낮음: 멈춘 마운트 훑기는 못 풂(뒤 호출 25초씩)·retainTmp 오류 삼킴·agy effort None 이면 `--model` 없음·복사 오류 file = hex id(화면은 패밀리 이름)
- platform/mod.rs 349줄 — 더하기 전 나눔 · 정할 문구: `기본 AI 가 정해지지 않았습니다.`·`38초 걸림`
- 쓸모없어질 키: L_AI_BADGE_DEFAULT_HINT·L_GEN_PROVIDER_AUTO·L_CONN_POP_AUTO(DF7 등에서)
- Mac 은 다음 릴리스 때(docs/nav-drafts/mac-survey.md)
## 주의
- 커밋 전 외부 앱 이름 0건(scratchpad names.txt) · app/.vitest/ 커밋 금지 · 태그는 사용자 승인 · 동시 발주 땐 바꾼 파일만 rustfmt
