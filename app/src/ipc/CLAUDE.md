# app/src/ipc — 백엔드 명령 경계

역할: 화면이 백엔드를 부르는 유일한 통로. Tauri `invoke`·Channel·JS 로그 플러그인을 감싸 타입 붙인 함수로 내보낸다.
설계: docs/design/baseline.md D1·D6·D6-1(실패 로그) · docs/design/design-format.md F4(자산 URL)·F7(대화 기록) · docs/design/connect.md 공개 명령 표 · docs/nav-drafts/s4-structure.md(H21·H22) · docs/nav-drafts/s5-structure.md · 연결 7종(ChatGPT 직접 연결 없음, 명세 F12 첫 줄) · F14 저장 기본 글(language 인자)

공개 진입점
- `index.ts` 에서 모듈별 묶음 export: `update`(check·install) · `smoke`(ready) · `app`(version) · `fonts`(list·upload·remove·layout) · `presets`(list·get·save·duplicate(id, language)·remove·validate·addLogo) · `settings`(get·recheck·setOrder·setEnabled(SubId, enabled)·saveKey·removeKey(키 연결 id)·unlockKeys·setModel(provider, model|null, effort|null)·refreshModels(provider)·setGeneral(General) → `General`·openLink(target), 반환 `AiOverview`(order·conns·disabled·auto·connBadge{state, dots[{id, lamp}]}·keyLocked·usage·modelsFailed(ConnId[])·general — 옛 rows·badge·defaultProvider 는 2026-12-15 삭제), 행 `choice{model, effort, models(고정 + 조회 모델), efforts, shorts?(고정 모델 id → 짧은 이름, 백엔드는 늘 보냄)}` / 로그인: `login(provider, switchAccount, onEvent)` → 구독 해제 함수(멈춤은 `loginCancel`)·`loginCancel`·`loginCode`(claude·codex)·`logout`, `LoginEvent`(태그 + `failed` 는 AppError 칸 펼침) / 타입 `SubId`(claude·codex·agy)·`ConnId`(7종)·`General` / F13: `usage(provider, force)` → `UsageRow{provider, windows, plan, fetchedAt, error, deferred, hidden}`·`setUsage(prefs)` → `UsagePrefs`) · `templates`(list·save(name, design, language)·remove) · `projects`(create(request, language)·saveDesign·rename·reapply·list·remove·open·history·recordEdit·undo, 없는 id 는 null, 목록 항목 `ListItem {id, meta|null}`, `EditRecord` 평평한 태그) · `jobs`(generate·edit → `{jobId, unsubscribe}`·cancel, 요청 `choice?: {provider, model, effort}|null`, `failed{code, params, retryOther}`, `EditEvent` 에 `edited{provider, design, changes, skipped}`) · `assets`(import·paste·clearTmp·assetUrl) · `assetUrl`·`AssetArea` · `AppError` · `call` · `toAppError` · `asAppError` · `log`
- `invoke.ts`: `call(cmd, args?, options?)`·`AppError`·`toAppError(e, cmd)`·`asAppError(e, cmd, scope?)`(toAppError + 바뀐 값(=E_IPC)만 `log.error("[scope ]<cmd> E_IPC")` — 화면의 오류 받기는 이것 하나)·`log.{error,warn,info}` 본체(로컬 파일을 import 하지 않음 — 순환 방지). 묶음 파일은 `./invoke` 를 import, `./index` 는 import 금지
- `assets.ts`: `assetUrl(area, key)` — Windows `http://popasset.localhost/<영역>/<키>`, 그 밖 `popasset://localhost/<영역>/<키>`. 인코딩 금지(convertFileSrc 금지). 키는 해시 키 형식, `builtin-fonts` 만 안전한 파일 이름. 밖이면 E_FORMAT throw. `import`(내부 이름 importFile)·`paste(remaining, nextIndex, language)` → `assets_paste` 반환 `Pasted{added, errors, empty, nextIndex}`(백엔드가 클립보드를 직접 읽음, 인자에 바이트·경로 없음)·`clearTmp`
- `jobs.ts`·`settings.login`: Channel 핸들러를 invoke 전에 단다. `unsubscribe` 는 핸들러를 비울 뿐 작업은 계속(멈춤은 `cancel`·`loginCancel`). 이벤트 타입은 백엔드 serde 모양을 손으로 옮김
- `overview.testkit.ts`(테스트 전용): `makeOverview(over?)` — 화면 테스트의 AiOverview 고정값 단일 원천(기본 = 구독 순서 claude→codex→agy·claude 자동·General 기본) · `subConn(id, over)`(choice.shorts 기본 `{}`)·`subConns(...rows)` — 새 칸(conns·auto·connBadge)으로 고정값을 직접 만듦. 테스트만 import(index 로 내보내지 않음, shell 테스트의 직접 import 는 예외)
- 실패는 `AppError { code, message, params }` 로 throw. AppError 형태가 아닌 값은 `toAppError` 가 `E_IPC`(params `{cmd}`)로 — 이 변환은 여기 한 곳만
- `AppError.message` 는 진단용(`<명령> <코드>`). 화면 문구는 `ui/messages.formatError` 가 만든다
- ipc 전용 DTO 타입(`UsageRow`·`UsagePrefs` 포함)은 각 묶음 파일에 백엔드 serde 모양 그대로 손으로(원천은 Rust dto, 설계 문서와 다르면 Rust). 저장 형식·레이아웃 타입은 `domain` 에서(gen 직접 import 금지). AiOverview 에 칸을 더하면 `makeOverview` 기본값을 함께 고친다

규칙
- 명령 이름 = 백엔드 `<모듈>_<동사>` 그대로, 인자 이름은 Rust snake_case 의 camelCase. 파일 1개 = 백엔드 모듈 1개. 함수는 묶음 안 동사(삭제는 `remove`)
- 저장 기본 글을 만드는 명령(presets.duplicate·templates.save·projects.create·assets.paste)은 `language: "ko" | "en"` 인자(Q10)를 받는다 — 값은 호출처가 그 시점 `getLanguage()` 로. ui 를 import 할 수 없어 타입은 리터럴 합(ui `Language` 와 같은 내용)
- 실패 로그(D6-1): 백엔드 형태 오류는 다시 남기지 않는다. E_IPC 만 `log.error`, invoke 전 사전 입력 거부는 `log.info` 한 줄. 인자·파일 이름·키는 찍지 않는다. `console.*` 금지, 로그 실패는 삼킴
- 파일 업로드는 `File` → `Uint8Array` raw 본문 + 헤더 `x-file-name`(encodeURIComponent). 경로를 받지 않는다. 크기 한도 초과는 invoke 전에 E_FILE_SIZE — 한도는 `domain` 의 limits
- API 키를 내려받는 함수는 만들지 않는다(끝 4자리만, F2). 키를 보내는 함수는 `settings.saveKey` 하나
- 진행 스트림은 Channel 로, 구독 해제 함수를 함께 돌려준다

의존
- 허용: `@tauri-apps/api`, `@tauri-apps/plugin-log`, `domain`
- 금지: `react`, `features`, `shell`, `ui`, `canvas`, `shared/messages.*.json`(문구는 화면 ui 만)

테스트: `npm test -- ipc` — `ipc.testkit.ts`(공용 모의, 먼저 import) + `ipc.test.ts`(log·asAppError·update·smoke·settings(get 새 칸·refreshModels·setEnabled·setGeneral·login Channel·loginCancel·loginCode·logout 포함)·assetUrl) · `ipc.files.test.ts`(assets import·paste·presets duplicate 의 language 포함) · `ipc.projects.test.ts`(create·templates.save language 포함) · `ipc.jobs.test.ts`
