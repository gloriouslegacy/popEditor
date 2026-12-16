#!/usr/bin/env bash
# popEditor Linux 스모크(docs/design/release.md R8 Linux, linux-release L8). smoke.ps1 과 같은 판정·출력 꼴.
#   사용: smoke.sh <AppImage 또는 로컬 바이너리> [--skip-update-verify]
#   필요: bash·jq·timeout·xvfb-run·dbus-run-session. 늘 dbus-run-session -- xvfb-run 안에서 자기 자신을 다시 실행한다
#   (따로 띄운 세션 버스라 single-instance·키링이 사용자 세션과 섞이지 않음).
#   FUSE 없는 환경의 AppImage 는 APPIMAGE_EXTRACT_AND_RUN=1 을 주면 그대로 넘긴다.
#   AI CLI(claude·codex·agy, ai/mod.rs)는 모든 단계에서 PATH 맨 앞의 가짜가 잡혀 실제 CLI 가 실행되지 않는다.
# 단계: T1.1 → T1.3 → T1.4 → T1.5 → T1.7 → T1.2 → T1.2-xdg. 모두 돌린 뒤 하나라도 실패면 종료 코드 1(전부 통과 0).
#   T1.4 는 피드 고정본(main)에 linux-x86_64 키가 들어간 뒤에만 통과한다. --skip-update-verify 로 건너뛴다.
#   T1.7 은 T1.5 동안 PATH 앞의 가짜 claude 가 받은 환경에 AppImage 경로(APPDIR 아래)가 없는지 본다.
#   로컬 바이너리면 가짜 APPDIR 을 만들어 넣는다(AppImage 는 AppRun 이 진짜 값을 넣음).
# HOME·XDG 폴더(런타임 포함)는 작업 폴더 안으로 돌리고 키링·에이전트·키 env 를 끊어 사용자 데이터·비밀을 건드리지 않는다.
# 세션 버스의 stderr 는 작업 폴더 session.log 로 간다. 통과하면 작업 폴더를 지우고, 실패면 남긴다.
# 환경변수·표식 필드 계약: app/src-tauri/src/smoke.rs, 데이터 폴더 실패 종료 코드 2: app/src-tauri/src/lib.rs.
# 피드 고정본을 다시 만드는 절차는 smoke.ps1 끝 주석(서명 값은 windows-x86_64·linux-x86_64 두 키에 같게).
set -u -o pipefail

FIXTURE_FEED_URL='https://raw.githubusercontent.com/gloriouslegacy/popEditor/main/app/scripts/fixtures/update-feed.json'
UNREACHABLE_FEED_URL='https://127.0.0.1:9/latest.json'
RUN_TIMEOUT=90
SECOND_INSTANCE_TIMEOUT=15
FAKE_CLI_TIMEOUT=30
UNSET_SMOKE_VARS=(-u POPEDITOR_SMOKE_OUT -u POPEDITOR_SMOKE_HOLD -u POPEDITOR_SMOKE_DATA_DIR
    -u POPEDITOR_SMOKE_UPDATE_URL -u POPEDITOR_SMOKE_AUTO_UPDATE)
# redact.rs SECRET_ENVS 와 같은 목록 + OPENROUTER_API_KEY.
SECRET_ENVS=(ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY OPENROUTER_API_KEY
    ANTHROPIC_AUTH_TOKEN ANTHROPIC_BASE_URL ANTHROPIC_CUSTOM_HEADERS ANTHROPIC_PROFILE
    ANTHROPIC_BEDROCK_BASE_URL ANTHROPIC_VERTEX_BASE_URL CLAUDE_CODE_USE_BEDROCK CLAUDE_CODE_USE_VERTEX
    CLAUDE_CODE_USE_FOUNDRY OPENAI_BASE_URL CODEX_API_KEY CODEX_ACCESS_TOKEN GOOGLE_GENAI_USE_VERTEXAI)

usage() {
    echo "usage: smoke.sh <AppImage or binary> [--skip-update-verify]" >&2
    echo "  AppImage without FUSE: set APPIMAGE_EXTRACT_AND_RUN=1 (passed through to the app)" >&2
    exit 64
}
for tool in jq timeout xvfb-run dbus-run-session; do
    command -v "$tool" >/dev/null || { echo "smoke: required tool not found: $tool" >&2; exit 64; }
done
[ $# -ge 1 ] && [ $# -le 2 ] || usage
SKIP_UPDATE_VERIFY=false
[ $# -eq 2 ] && { [ "$2" = --skip-update-verify ] || usage; SKIP_UPDATE_VERIFY=true; }
APP=$(realpath -e -- "$1") && [ -f "$APP" ] && [ -x "$APP" ] || { echo "smoke: not an executable file: $1" >&2; exit 64; }
HERE=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
VERSION=$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$HERE/../src-tauri/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "smoke: package version not found in src-tauri/Cargo.toml" >&2; exit 1; }

# 작업 폴더는 mktemp 가 만든 popeditor-smoke.XXXXXX 폴더여야 한다. 가짜 CLI 스크립트에 작은따옴표로 넣으므로 안전한 글자만.
valid_work() {
    case "$1" in */popeditor-smoke.??????) ;; *) return 1 ;; esac
    case "$1" in *[!A-Za-z0-9/._-]*) return 1 ;; esac
    [ -d "$1" ] && [ ! -L "$1" ]
}

# 사용자 Wayland 세션이 있으면 GTK 가 그리로 붙어 Xvfb 를 쓰지 않는다. 런타임 폴더를 돌려야
# 세션 버스가 띄운 키링·gvfs 가 사용자 것(/run/user/<uid>)에 붙지 않는다.
isolate() {
    export HOME="$WORK/home" XDG_RUNTIME_DIR="$WORK/run"
    export XDG_DATA_HOME="$HOME/.local/share" XDG_CONFIG_HOME="$HOME/.config"
    export XDG_CACHE_HOME="$HOME/.cache" XDG_STATE_HOME="$HOME/.local/state"
    unset WAYLAND_DISPLAY GNOME_KEYRING_CONTROL SSH_AUTH_SOCK GPG_AGENT_INFO "${SECRET_ENVS[@]}"
    export GDK_BACKEND=x11 GIO_USE_VFS=local
}

if [ -z "${POPEDITOR_SMOKE_SH_WORK:-}" ]; then
    WORK=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/popeditor-smoke.XXXXXX") || exit 1
    valid_work "$WORK" || { echo "smoke: work dir path has unsupported characters: $WORK" >&2; exit 64; }
    export POPEDITOR_SMOKE_SH_WORK="$WORK"
    isolate
    unset DBUS_SESSION_BUS_ADDRESS XAUTHORITY
    mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR"
    chmod 700 "$XDG_RUNTIME_DIR"
    echo "smoke session log=$WORK/session.log"
    # fd 4 = 원래 stderr(xvfb-run 은 fd 3 을 닫는다): 안쪽 스크립트 오류는 화면으로, 세션 버스 소음만 파일로.
    dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' "$BASH" "${BASH_SOURCE[0]}" "$@" 4>&2 2>>"$WORK/session.log"
    rc=$?
    # 세션 버스가 끝나야 문서 포털이 런타임 폴더 안 FUSE 마운트를 푼다. 그래서 지우기는 바깥에서.
    if [ "$rc" -eq 0 ]; then rm -rf -- "$WORK"; fi
    exit "$rc"
fi
if { true >&4; } 2>/dev/null; then exec 2>&4 4>&-; fi
WORK=$POPEDITOR_SMOKE_SH_WORK
# 부모 환경에 표식만 넣어 격리를 건너뛰는 실행을 막는다.
if ! valid_work "$WORK" || [ "$HOME" != "$WORK/home" ]; then
    echo "smoke: POPEDITOR_SMOKE_SH_WORK is set but this is not an isolated inner run, refusing" >&2
    exit 64
fi
isolate
SESSION_LOG="$WORK/session.log"
# 로그 플러그인 위치 = Tauri app_log_dir(Linux: 데이터 폴더 안 logs, tauri.conf.json identifier).
APP_LOG_DIR="$XDG_DATA_HOME/io.github.gloriouslegacy.popeditor/logs"
APP_OUTPUT="$WORK/app-output.log"
CLAUDE_ENV="$WORK/claude-env.txt"
CLAUDE_RECORD="$WORK/claude-record"
APPDIR_SEEN="$WORK/appdir.txt"
HOLD_PID_FILE="$WORK/hold.pid"

# 가짜 CLI: claude 는 기록 표지가 있을 때(T1.5 의 A)만 T1.7 에 필요한 env 줄을 남긴다.
mkdir -p "$WORK/fakebin"
cat >"$WORK/fakebin/claude" <<EOF
#!/bin/sh
if [ -f '$CLAUDE_RECORD' ]; then env | grep -E '^(APPDIR|APPIMAGE|PATH|LD_LIBRARY_PATH)=' >'$CLAUDE_ENV'; fi
echo '{"loggedIn":false}'
EOF
printf '#!/bin/sh\nexit 1\n' >"$WORK/fakebin/codex"
printf '#!/bin/sh\nexit 1\n' >"$WORK/fakebin/agy"
chmod +x "$WORK/fakebin/claude" "$WORK/fakebin/codex" "$WORK/fakebin/agy"
export PATH="$WORK/fakebin:$PATH"

# 중단(INT·TERM)·종료 때 T1.5 의 A 를 정리한다(A 는 단계 서브셸이 띄우므로 pid 를 파일로 받는다).
stop_hold() {
    if [ -f "$HOLD_PID_FILE" ]; then kill "$(cat -- "$HOLD_PID_FILE")" 2>/dev/null; fi
    rm -f -- "$HOLD_PID_FILE"
}
trap stop_hold EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# ---- 판정 ----

# 실행 결과(종료 코드, 표식 파일)를 기대와 비교해 문제를 한 줄씩 낸다(출력 없음 = 통과).
# 기대: key=<JSON 값>, v=1 은 늘 확인. 값은 jq -c 표현으로 비교(타입까지 같아야 함).
run_problems() {
    local rc=$1 want_rc=$2 marker=$3 pair key want got
    shift 3
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ] || [ "$rc" -eq 143 ]; then echo 'timed out, process killed'
    elif [ "$rc" -ne "$want_rc" ]; then echo "exit code $rc, expected $want_rc"; fi
    [ -f "$marker" ] || { echo 'marker missing'; return; }
    jq -e 'type == "object"' "$marker" >/dev/null 2>&1 || { echo 'marker not a JSON object'; return; }
    for pair in v=1 "$@"; do
        key=${pair%%=*}
        want=$(jq -cn "${pair#*=}")
        if ! jq -e --arg k "$key" 'has($k)' "$marker" >/dev/null; then
            echo "marker.$key missing, expected $want"
            continue
        fi
        got=$(jq -c --arg k "$key" '.[$k]' "$marker")
        [ "$got" = "$want" ] || echo "marker.$key=$got, expected $want"
    done
}

# T1.1: 표식 dataDir 이 실제 폴더여야 한다(표식이 없거나 칸이 없으면 run_problems 가 이미 보고).
data_dir_problem() {
    local dir
    dir=$(jq -r 'if type == "object" and (.dataDir | type) == "string" then .dataDir else empty end' "$1" 2>/dev/null)
    if [ -n "$dir" ] && [ ! -d "$dir" ]; then echo "dataDir is not an existing folder: $dir"; fi
}

# ---- 실행 ----

# 스모크 변수는 부모 환경에서 물려받지 않고 인자(VAR=값)로만 넘긴다.
# 제한 시간을 넘기면 timeout 이 프로세스 그룹째 죽인다(종료 코드 124, 안 죽으면 5초 뒤 KILL 로 137, 밖에서 TERM 이면 143).
start_app() {
    local limit=$1
    shift
    timeout -k 5 "$limit" env "${UNSET_SMOKE_VARS[@]}" "$@" "$APP" >>"$APP_OUTPUT" 2>&1
}

json_str() { jq -cn --arg s "$1" '$s'; }

# 단계 경계: 본문이 낸 문제 줄을 모아 판정하고, 실패면 표식·로그 폴더를 출력한다.
step() {
    local name=$1 marker="$WORK/marker-$1.json" t0 tenths problems
    shift
    t0=$(date +%s%N)
    echo "smoke step=$name start"
    rm -f -- "$marker"
    problems=$("$@" "$marker")
    tenths=$((($(date +%s%N) - t0) / 100000000))
    if [ -z "$problems" ]; then
        echo "smoke step=$name result=ok elapsed=$((tenths / 10)).$((tenths % 10))s"
        return 0
    fi
    echo "smoke step=$name result=FAIL elapsed=$((tenths / 10)).$((tenths % 10))s"
    while IFS= read -r line; do echo "  problem: $line"; done <<<"$problems"
    echo "  marker path=$marker"
    echo "  marker json=$(if [ -f "$marker" ]; then cat -- "$marker"; else echo '(none)'; fi)"
    echo "  app log dir=$APP_LOG_DIR"
    echo "  app output tail=$APP_OUTPUT"
    tail -n 20 -- "$APP_OUTPUT" 2>/dev/null | sed 's/^/    /'
    echo "  session log tail=$SESSION_LOG"
    tail -n 20 -- "$SESSION_LOG" 2>/dev/null | sed 's/^/    /'
    return 1
}

t1_1() {
    start_app "$RUN_TIMEOUT" POPEDITOR_SMOKE_OUT="$1"
    run_problems $? 0 "$1" screen='"home"' "version=$(json_str "$VERSION")" dataDirExists=true error=null
    data_dir_problem "$1"
}

t1_3() {
    start_app "$RUN_TIMEOUT" POPEDITOR_SMOKE_OUT="$1" POPEDITOR_SMOKE_UPDATE_URL="$UNREACHABLE_FEED_URL"
    run_problems $? 0 "$1" screen='"home"' update='"failed"'
}

t1_4() {
    start_app "$RUN_TIMEOUT" POPEDITOR_SMOKE_OUT="$1" POPEDITOR_SMOKE_UPDATE_URL="$FIXTURE_FEED_URL" POPEDITOR_SMOKE_AUTO_UPDATE=1
    run_problems $? 0 "$1" update='"E_UPDATE_VERIFY"' "version=$(json_str "$VERSION")"
}

# 0.5초 간격으로 파일이 생길 때까지(최대 $2 초) 기다린다. HOLD 프로세스가 끝나면 그만 기다린다.
wait_file() {
    local i
    for ((i = 0; i < $2 * 2; i++)); do
        [ -f "$1" ] && return 0
        kill -0 "$HOLD_PID" 2>/dev/null || break
        sleep 0.5
    done
    [ -f "$1" ]
}

# T1.5(+T1.7 기록): HOLD 로 A 실행 → 표식 대기 → 가짜 claude 기록 대기 → B 실행 → B 15초 안 종료, A 표식 secondInstance=true 후 A 종료.
t1_5() {
    local m=$1 appdir="$WORK/.mount_popsmoke" rc i
    local -a appimage_env=()
    rm -f -- "$CLAUDE_ENV" "$APPDIR_SEEN"
    case "$APP" in
        *.AppImage | *.appimage) ;;
        *)
            appimage_env=(APPDIR="$appdir" APPIMAGE="$WORK/popEditor.AppImage" PATH="$appdir/usr/bin:$PATH"
                LD_LIBRARY_PATH="$appdir/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}")
            ;;
    esac
    : >"$CLAUDE_RECORD"
    # 함수가 아닌 단순 명령이라 $! 가 timeout 자신이다(TERM 을 받으면 앱 프로세스 그룹에 넘긴다).
    timeout -k 5 "$RUN_TIMEOUT" env "${UNSET_SMOKE_VARS[@]}" "${appimage_env[@]}" \
        POPEDITOR_SMOKE_OUT="$m" POPEDITOR_SMOKE_HOLD=1 "$APP" >>"$APP_OUTPUT" 2>&1 &
    HOLD_PID=$!
    echo "$HOLD_PID" >"$HOLD_PID_FILE"
    if ! wait_file "$m" "$RUN_TIMEOUT"; then
        if kill -0 "$HOLD_PID" 2>/dev/null; then
            echo "instance A wrote no marker within ${RUN_TIMEOUT}s (still running, killed)"
        else
            echo "instance A exited before writing a marker"
        fi
        stop_hold
        rm -f -- "$CLAUDE_RECORD"
        return
    fi
    running_appdir "$m" >"$APPDIR_SEEN"
    wait_file "$CLAUDE_ENV" "$FAKE_CLI_TIMEOUT" || true
    rm -f -- "$CLAUDE_RECORD"
    # B 는 스모크 변수 없이 띄운다: single-instance 가 B 를 끝내지 못하면 일반 창으로 남아 시간 초과가 된다.
    start_app "$SECOND_INSTANCE_TIMEOUT"
    rc=$?
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then echo "instance B still running after ${SECOND_INSTANCE_TIMEOUT}s"; fi
    for ((i = 0; i < SECOND_INSTANCE_TIMEOUT * 2; i++)); do
        kill -0 "$HOLD_PID" 2>/dev/null || break
        sleep 0.5
    done
    stop_hold
    wait "$HOLD_PID"
    rc=$?
    run_problems "$rc" 0 "$m" screen='"home"' secondInstance=true
}

# 실행 중인 A(env 에 이 표식 경로가 있는 프로세스)의 APPDIR 값. 로컬 바이너리는 가짜 값, AppImage 는 AppRun 이 넣은 값.
running_appdir() {
    local env_file value
    for env_file in /proc/[0-9]*/environ; do
        grep -qazxF -e "POPEDITOR_SMOKE_OUT=$1" "$env_file" 2>/dev/null || continue
        value=$(grep -az '^APPDIR=' "$env_file" 2>/dev/null | tr -d '\0')
        if [ -n "$value" ]; then
            echo "${value#APPDIR=}"
            return
        fi
    done
}

# T1.7: T1.5 의 가짜 claude 가 받은 환경에 AppImage 변수·APPDIR 값·AppImage 마운트 경로가 없어야 한다.
t1_7() {
    local appdir
    [ -f "$CLAUDE_ENV" ] || { echo "fake claude was not run during T1.5 (no $CLAUDE_ENV)"; return; }
    appdir=$(cat -- "$APPDIR_SEEN" 2>/dev/null)
    [ -n "$appdir" ] || echo "APPDIR of instance A was not found in /proc during T1.5"
    grep -E '^(APPDIR|APPIMAGE)=' "$CLAUDE_ENV" | sed 's/^/child env has /'
    grep -F -e '/.mount_' "$CLAUDE_ENV" | sed 's/^/child env has AppImage mount path: /'
    if [ -n "$appdir" ]; then grep -F -e "$appdir" "$CLAUDE_ENV" | sed 's/^/child env has APPDIR path: /'; fi
}

blocked_dir() {
    local blocker="$WORK/blocked-data-dir"
    echo 'a file in the way of the data dir' >"$blocker"
    echo "$blocker/$1"
}

t1_2() {
    start_app "$RUN_TIMEOUT" POPEDITOR_SMOKE_OUT="$1" POPEDITOR_SMOKE_DATA_DIR="$(blocked_dir data)"
    run_problems $? 2 "$1" error='"E_DATA_DIR"' dataDirExists=false
}

# 추가 ①: 스모크 덮어쓰기 없이 XDG_DATA_HOME 이 막혀도(로그 폴더도 그 안) 종료 2·E_DATA_DIR.
t1_2_xdg() {
    start_app "$RUN_TIMEOUT" POPEDITOR_SMOKE_OUT="$1" XDG_DATA_HOME="$(blocked_dir xdg)"
    run_problems $? 2 "$1" error='"E_DATA_DIR"' dataDirExists=false
}

# ---- 본문 ----

echo "smoke start app=$APP version=$VERSION work=$WORK skipUpdateVerify=$SKIP_UPDATE_VERIFY"
failed=0
step T1.1 t1_1 || failed=$((failed + 1))
step T1.3 t1_3 || failed=$((failed + 1))
if [ "$SKIP_UPDATE_VERIFY" = true ]; then echo 'smoke step=T1.4 result=skipped'; else
    step T1.4 t1_4 || failed=$((failed + 1))
fi
step T1.5 t1_5 || failed=$((failed + 1))
step T1.7 t1_7 || failed=$((failed + 1))
step T1.2 t1_2 || failed=$((failed + 1))
step T1.2-xdg t1_2_xdg || failed=$((failed + 1))

if [ "$failed" -gt 0 ]; then
    echo "smoke result=FAIL failed=$failed work=$WORK app_log_dir=$APP_LOG_DIR app_output=$APP_OUTPUT"
    exit 1
fi
echo 'smoke result=ok'
exit 0
