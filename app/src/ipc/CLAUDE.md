# app/src/ipc — 백엔드 명령 경계

역할: 화면이 백엔드를 부르는 유일한 통로. Tauri `invoke`·Channel·JS 로그 플러그인을 감싸 타입 붙인 함수로 내보낸다.
설계: docs/design/baseline.md D1·D6·D6-1(실패 로그) · docs/design/design-format.md F4(자산 URL) · docs/nav-drafts/s4-structure.md(H21·H22)

공개 진입점
- `index.ts` 에서 모듈별 묶음 export: `update`(check·install) · `smoke`(ready) · `app`(version) · `fonts`(list·upload·remove·layout) · `presets`(list·get·save·duplicate·remove·validate·addLogo) · `settings`(get·recheck·setOrder·setAuth·saveKey·removeKey, 반환 `AiOverview`) · `templates`(list·save·remove) · `projects`(create·saveDesign·rename·reapply·list·remove·open, 없는 id 는 null, 목록 항목 `ListItem {id, meta|null}` — 손상은 meta null) · `jobs`(generate → `{jobId, unsubscribe}`·cancel) · `assets`(import·clearTmp·assetUrl) · `assetUrl`·`AssetArea` · `AppError` · `call` · `toAppError` · `log`
- `invoke.ts`: `call(cmd, args?, options?)`·`AppError`·`toAppError(e, cmd)`·`log.{error,warn,info}` 본체(로컬 파일을 import 하지 않음 — 순환 방지). options 는 Tauri `InvokeOptions`(headers). 묶음 파일은 `./invoke` 를 import, `./index` 는 import 금지
- `assets.ts`: `assetUrl(area, key)` — 명령이 아닌 URL 헬퍼. Windows `http://popasset.localhost/<영역>/<키>`, 그 밖 `popasset://localhost/<영역>/<키>`. 인코딩 금지(convertFileSrc 금지 — `/` 가 %2F 로 404). 키는 해시 키 형식, `builtin-fonts` 만 안전한 파일 이름. 밖이면 E_FORMAT throw. `import`(예약어라 내부 이름 importFile)·`clearTmp`
- `jobs.ts`: Channel 핸들러를 invoke 전에 단다. `unsubscribe` 는 핸들러를 비울 뿐 작업은 계속(멈춤은 `cancel`). JobEvent 타입은 백엔드 serde 모양을 손으로 옮김(경고는 domain `DesignWarning` 별칭)
- 실패는 `AppError { code, message, params }` 로 throw. AppError 형태가 아닌 값은 `toAppError` 가 `E_IPC`(params `{cmd}`)로 — 이 변환은 여기 한 곳만
- `AppError.message` 는 진단용(`<명령> <코드>`). 화면 문구는 `ui/messages.formatError` 가 카탈로그로 만든다
- ipc 전용 DTO 타입(요청·응답 묶음, `fonts.TextInput` 등)은 각 묶음 파일에 백엔드 serde 모양 그대로 손으로. 저장 형식·레이아웃 타입은 `domain` 에서(gen 직접 import 금지, `../domain` 으로만)

규칙
- 명령 이름 = 백엔드 `<모듈>_<동사>` 그대로. 파일 1개 = 백엔드 모듈 1개. 함수는 묶음 안 동사(삭제는 `remove`)
- 실패 로그(D6-1): 백엔드 형태 오류는 다시 남기지 않는다. E_IPC 만 `log.error`, invoke 전 사전 입력 거부는 `log.info` 한 줄. 인자·파일 이름·키는 찍지 않는다. `console.*` 금지, 로그 실패는 삼킴
- 파일 업로드는 `File` → `Uint8Array` raw 본문 + 헤더 `x-file-name`(encodeURIComponent). 경로를 받지 않는다. 크기 한도 초과는 invoke 전에 E_FILE_SIZE — 한도는 `domain` 의 limits(첨부는 limits.json, 폰트 30MB·로고 10MB 는 아직 코드 상수)
- API 키를 내려받는 함수는 만들지 않는다(끝 4자리만 내려옴, F2). 키를 보내는 함수는 `settings.saveKey` 하나
- 진행 스트림은 Channel 로, 구독 해제 함수를 함께 돌려준다

의존
- 허용: `@tauri-apps/api`, `@tauri-apps/plugin-log`, `domain`
- 금지: `react`, `features`, `shell`, `ui`, `canvas`, `shared/messages.ko.json`

테스트: `npm test -- ipc` — `ipc.testkit.ts`(공용 모의, 각 테스트가 `./index` 보다 먼저 import) + `ipc.test.ts`(log·update·smoke·settings·assetUrl) · `ipc.files.test.ts`(fonts·presets·assets·크기 경계) · `ipc.projects.test.ts`(templates·projects·fonts.layout) · `ipc.jobs.test.ts`(Channel·구독 해제)
