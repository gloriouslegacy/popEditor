# app/src/domain — 화면 쪽 도메인 타입
역할: 저장 형식(Rust core)이나 수치 한계가 바뀔 때 수정된다(대부분 생성물 갱신)
설계: docs/design/design-format.md F1 · docs/design/baseline.md D2

공개 진입점: `index.ts` — `gen/` 타입 21개 재수출 · `limits`·`type Limits`(app/shared/limits.json 을 freeze 한 readonly 값) · `isInSafeArea`(안전 여백 침범 판정, Rust 와 공유 fixture — 도입은 필요한 화면 발주 때)

의존
- 들어오는 것: features·ipc·canvas
- 나가는 것: `app/shared/limits.json` · `app/shared/fixtures/`(테스트)
- 금지(eslint 가 막음): react·`@tauri-apps/*`·ui·features·ipc·shell·prototype

| 파일 | 역할 |
|---|---|
| gen/*.ts | ts-rs 생성 타입 — 손으로 고치지 않는다(`cargo test -p popeditor-core` 로 갱신, 커밋) |
| limits.ts | limits.json 읽기·타입 |
| safeArea.ts | 회전 포함 상자의 안전 여백 침범 판정(나중) |
| index.ts | 재수출(gen 에 타입이 늘면 여기도 추가) |

규칙
- 검증 규칙을 여기서 새로 만들지 않는다(범위 검사만, 그 밖은 백엔드 명령). 예외는 safeArea 1개
- 숫자 비교는 값으로(Rust 는 0.0, JS 는 0 으로 씀). JSON fixture 는 `as Design` 으로 받고 kind 는 런타임 검사

테스트: `npm test -- domain` — 공유 fixture kind 집합, limits 키가 Rust `Limits` 필드와 같은지
