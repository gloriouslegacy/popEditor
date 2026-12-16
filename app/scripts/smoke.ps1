#Requires -Version 7.0
<#
.SYNOPSIS
  popEditor Windows 스모크(CI 전용, docs/design/release.md R8). 배포 설치 파일 그대로를 무인 설치하고
  스모크 모드로 명세 F1 의 T1.1~T1.5 를 확인한다. pwsh 7 로 실행(GitHub windows 러너 기본 셸).

.DESCRIPTION
  단계(R8 순서):
    1 install   : <setup>.exe /S /D=<RUNNER_TEMP>\popEditor (180초)
    2 find-exe  : 설치 폴더(없으면 %LOCALAPPDATA% 아래 이번 설치가 만든 폴더)의 *.exe(uninstall 제외) 1개
    3 T1.1      : 스모크 모드 → 90초 안 종료 0, 표식 screen=home·version=Cargo 버전·dataDirExists=true, 폴더 실재
    4 T1.3      : 피드 = 닿지 않는 주소 → update=failed, screen=home
    5 T1.4      : 피드 = fixtures/update-feed.json(main), 자동 설치 → update=E_UPDATE_VERIFY, version 그대로
                  update 모듈(D6) 전에는 실패가 정상이다. -SkipUpdateVerify 로 건너뛴다.
    6 T1.5      : HOLD 로 A 실행 → 표식 대기 → B 실행 → B 15초 안 종료, A 표식 secondInstance=true 후 A 종료
    7 T1.2      : 데이터 폴더 = 파일로 막힌 경로 → 종료 코드 2, 표식 error=E_DATA_DIR
  1·2 단계가 실패하면 바로 중단, 3~7 은 모두 돌린 뒤 하나라도 실패면 종료 코드 1(전부 통과 0).
  실패한 단계마다 표식 JSON(경로·내용)과 앱 로그 폴더 경로를 출력한다.
  환경변수·표식 필드 계약: app/src-tauri/src/smoke.rs, 데이터 폴더 실패 종료 코드 2: app/src-tauri/src/lib.rs.
  피드 고정본을 다시 만드는 절차는 파일 끝 주석.

.PARAMETER Installer
  NSIS 설치 파일(*-setup.exe) 경로.

.PARAMETER SkipUpdateVerify
  5단계(T1.4)를 건너뛴다.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [switch]$SkipUpdateVerify
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$SmokeVars = 'POPEDITOR_SMOKE_OUT', 'POPEDITOR_SMOKE_HOLD', 'POPEDITOR_SMOKE_DATA_DIR',
    'POPEDITOR_SMOKE_UPDATE_URL', 'POPEDITOR_SMOKE_AUTO_UPDATE'
$FixtureFeedUrl = 'https://raw.githubusercontent.com/gloriouslegacy/popEditor/main/app/scripts/fixtures/update-feed.json'
$UnreachableFeedUrl = 'https://127.0.0.1:9/latest.json'
$InstallTimeoutSec = 180
$RunTimeoutSec = 90
$SecondInstanceTimeoutSec = 15
$ExitOk = 0
$ExitDataDir = 2

# ---- 판정(순수 함수: Windows 없이 시험 가능) ----

function Get-CargoVersion([string]$Path) {
    $m = [regex]::Match((Get-Content -Raw -LiteralPath $Path), '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $m.Success) { throw "package version not found in $Path" }
    $m.Groups[1].Value
}

# 설치 폴더의 앱 exe(uninstall 제외)가 정확히 1개여야 한다(실행 파일 이름 규칙에 기대지 않음).
function Get-AppExe([string]$Dir) {
    $exes = @(Get-ChildItem -LiteralPath $Dir -Filter *.exe -File | Where-Object Name -NotLike '*uninstall*')
    if ($exes.Count -ne 1) { throw "expected 1 app exe in $Dir, found $($exes.Count): $($exes.Name -join ', ')" }
    $exes[0].FullName
}

# 지정 폴더에 exe 가 없으면 설치기가 /D 를 무시한 것: $SearchRoot 아래에서 이번 설치($Since 이후)가 만든 uninstall.exe 의 폴더.
function Find-InstallDir([string]$Preferred, [string]$SearchRoot, [datetime]$Since) {
    if ((Test-Path -LiteralPath $Preferred) -and (Get-ChildItem -LiteralPath $Preferred -Filter *.exe -File)) { return $Preferred }
    $dirs = @(Get-ChildItem -LiteralPath $SearchRoot -Filter uninstall.exe -File -Recurse -Depth 2 -ErrorAction SilentlyContinue |
        Where-Object LastWriteTime -GE $Since | ForEach-Object DirectoryName | Sort-Object -Unique)
    if ($dirs.Count -ne 1) { throw "install dir not in $Preferred nor uniquely under $SearchRoot (candidates: $($dirs -join ', '))" }
    $dirs[0]
}

# 표식 원문 → { Text, Json, ParseError }. 파일이 없었으면 Text 가 $null.
function ConvertFrom-MarkerText($Text) {
    $r = [pscustomobject]@{ Text = $Text; Json = $null; ParseError = $null }
    if ($null -ne $Text) {
        try { $r.Json = ConvertFrom-Json -InputObject $Text } catch { $r.ParseError = $_.Exception.Message }
    }
    $r
}

# 실행 결과({ TimedOut, ExitCode, Marker })를 기대와 비교해 문제를 한 줄씩 낸다(출력 없음 = 통과).
# $Expect: 표식 필드 → 기대값($null = JSON null). v=1 은 늘 확인. 값은 JSON 표현으로 비교(타입까지 같아야 함).
function Get-RunProblems($Run, [int]$ExitCode, [hashtable]$Expect) {
    if ($Run.TimedOut) { 'timed out, process killed' }
    elseif ($Run.ExitCode -ne $ExitCode) { "exit code $($Run.ExitCode), expected $ExitCode" }
    $m = $Run.Marker
    if ($null -eq $m.Text) { return 'marker missing' }
    if ($m.ParseError) { return "marker not JSON: $($m.ParseError)" }
    $want = @{ v = 1 }
    foreach ($k in $Expect.Keys) { $want[$k] = $Expect[$k] }
    foreach ($k in $want.Keys) {
        $exp = ConvertTo-Json -InputObject $want[$k] -Compress
        $prop = $m.Json.PSObject.Properties[$k]
        if ($null -eq $prop) { "marker.$k missing, expected $exp"; continue }
        $got = ConvertTo-Json -InputObject $prop.Value -Compress
        if ($got -ne $exp) { "marker.$k=$got, expected $exp" }
    }
}

# T1.1: 표식 dataDir 이 실제 폴더여야 한다(표식이 없거나 칸이 없으면 Get-RunProblems 가 이미 보고).
function Get-DataDirProblem($Run) {
    if ($null -eq $Run.Marker.Json) { return }
    $dir = $Run.Marker.Json.PSObject.Properties['dataDir']
    if ($dir -and -not [IO.Directory]::Exists("$($dir.Value)")) { "dataDir is not an existing folder: $($dir.Value)" }
}

# ---- 실행(Windows 프로세스) ----

# 스모크 변수는 부모 환경에서 물려받지 않고 $Vars 로만 넘긴다.
function Start-Proc([string]$File, [string]$Arguments = '', [hashtable]$Vars = @{}) {
    $psi = [Diagnostics.ProcessStartInfo]::new($File, $Arguments)
    $psi.UseShellExecute = $false
    foreach ($k in $SmokeVars) { [void]$psi.Environment.Remove($k) }
    foreach ($k in $Vars.Keys) { $psi.Environment[$k] = $Vars[$k] }
    [Diagnostics.Process]::Start($psi)
}

# 제한 시간 안에 끝나면 $true, 아니면 프로세스 트리를 죽이고 $false.
function Wait-Proc([Diagnostics.Process]$Process, [int]$TimeoutSec) {
    if ($Process.WaitForExit($TimeoutSec * 1000)) { $Process.WaitForExit(); return $true }
    $Process.Kill($true)
    $false
}

function Read-MarkerFile([string]$Path) {
    if (Test-Path -LiteralPath $Path -PathType Leaf) { Get-Content -Raw -LiteralPath $Path } else { $null }
}

function Complete-Run([Diagnostics.Process]$Process, [int]$TimeoutSec, [string]$MarkerPath) {
    $exited = Wait-Proc $Process $TimeoutSec
    [pscustomobject]@{
        TimedOut = -not $exited
        ExitCode = if ($exited) { $Process.ExitCode } else { $null }
        Marker   = ConvertFrom-MarkerText (Read-MarkerFile $MarkerPath)
    }
}

function Invoke-App([string]$MarkerPath, [hashtable]$Vars = @{}) {
    Remove-Item -LiteralPath $MarkerPath -ErrorAction Ignore
    $p = Start-Proc $AppExe -Vars ($Vars + @{ POPEDITOR_SMOKE_OUT = $MarkerPath })
    Complete-Run $p $RunTimeoutSec $MarkerPath
}

# 단계 경계: 본문이 낸 문제 줄(또는 예외)을 모아 판정하고, 실패면 표식·로그 폴더를 출력한다. 통과면 $true.
function Invoke-Step([string]$Name, [scriptblock]$Body) {
    $marker = Join-Path $Work "marker-$Name.json"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Write-Host "smoke step=$Name start"
    try { $problems = @(& $Body $marker) }
    catch {
        $problems = @("error: $($_.Exception.Message)")
        Write-Host $_.ScriptStackTrace
    }
    $elapsed = 'elapsed={0:N1}s' -f $sw.Elapsed.TotalSeconds
    if ($problems.Count -eq 0) {
        Write-Host "smoke step=$Name result=ok $elapsed"
        return $true
    }
    Write-Host "smoke step=$Name result=FAIL $elapsed"
    foreach ($p in $problems) { Write-Host "  problem: $p" }
    $text = Read-MarkerFile $marker
    Write-Host "  marker path=$marker"
    Write-Host "  marker json=$(if ($null -eq $text) { '(none)' } else { $text })"
    Write-Host "  app log dir=$AppLogDir"
    $false
}

# ---- 본문 ----

$TempRoot = $env:RUNNER_TEMP ?? [IO.Path]::GetTempPath()
$Work = Join-Path $TempRoot 'popeditor-smoke'
$InstallDir = Join-Path $TempRoot 'popEditor'
# 로그 플러그인 위치 = Tauri app_log_dir(Windows: %LOCALAPPDATA%\<identifier>\logs, tauri.conf.json identifier).
$AppLogDir = Join-Path $env:LOCALAPPDATA 'io.github.gloriouslegacy.popeditor\logs'
$Version = Get-CargoVersion (Join-Path $PSScriptRoot '..\src-tauri\Cargo.toml')
$AppExe = $null
New-Item -ItemType Directory -Force -Path $Work | Out-Null
Write-Host "smoke start installer=$Installer version=$Version work=$Work skipUpdateVerify=$SkipUpdateVerify"

$installed = Invoke-Step 'install' {
    $script:InstallSince = (Get-Date).AddSeconds(-5)
    $p = Start-Proc (Resolve-Path -LiteralPath $Installer).Path "/S /D=$InstallDir"
    if (-not (Wait-Proc $p $InstallTimeoutSec)) { return "installer timed out after ${InstallTimeoutSec}s" }
    if ($p.ExitCode -ne 0) { "installer exit code $($p.ExitCode)" }
}
if (-not $installed) { exit 1 }
if (-not (Invoke-Step 'find-exe' { $script:AppExe = Get-AppExe (Find-InstallDir $InstallDir $env:LOCALAPPDATA $InstallSince) })) { exit 1 }
Write-Host "smoke app exe=$AppExe"

$results = @(
    Invoke-Step 'T1.1' {
        param($m)
        $run = Invoke-App $m
        Get-RunProblems $run $ExitOk @{ screen = 'home'; version = $Version; dataDirExists = $true; error = $null }
        Get-DataDirProblem $run
    }
    Invoke-Step 'T1.3' {
        param($m)
        $run = Invoke-App $m @{ POPEDITOR_SMOKE_UPDATE_URL = $UnreachableFeedUrl }
        Get-RunProblems $run $ExitOk @{ screen = 'home'; update = 'failed' }
    }
    if ($SkipUpdateVerify) { Write-Host 'smoke step=T1.4 result=skipped' } else {
        Invoke-Step 'T1.4' {
            param($m)
            $run = Invoke-App $m @{ POPEDITOR_SMOKE_UPDATE_URL = $FixtureFeedUrl; POPEDITOR_SMOKE_AUTO_UPDATE = '1' }
            Get-RunProblems $run $ExitOk @{ update = 'E_UPDATE_VERIFY'; version = $Version }
        }
    }
    Invoke-Step 'T1.5' {
        param($m)
        Remove-Item -LiteralPath $m -ErrorAction Ignore
        $a = Start-Proc $AppExe -Vars @{ POPEDITOR_SMOKE_OUT = $m; POPEDITOR_SMOKE_HOLD = '1' }
        try {
            $deadline = (Get-Date).AddSeconds($RunTimeoutSec)
            while (-not (Test-Path -LiteralPath $m) -and -not $a.HasExited -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
            if (-not (Test-Path -LiteralPath $m)) { return "instance A wrote no marker within ${RunTimeoutSec}s (exited=$($a.HasExited))" }
            # B 는 스모크 변수 없이 띄운다: single-instance 가 B 를 끝내지 못하면 일반 창으로 남아 시간 초과가 된다.
            $b = Start-Proc $AppExe
            if (-not (Wait-Proc $b $SecondInstanceTimeoutSec)) { return "instance B still running after ${SecondInstanceTimeoutSec}s" }
            $run = Complete-Run $a $SecondInstanceTimeoutSec $m
            Get-RunProblems $run $ExitOk @{ screen = 'home'; secondInstance = $true }
        }
        finally { if (-not $a.HasExited) { $a.Kill($true) } }
    }
    Invoke-Step 'T1.2' {
        param($m)
        $blocker = Join-Path $Work 'blocked-data-dir'
        Set-Content -LiteralPath $blocker -Value 'a file in the way of the data dir'
        $run = Invoke-App $m @{ POPEDITOR_SMOKE_DATA_DIR = (Join-Path $blocker 'data') }
        Get-RunProblems $run $ExitDataDir @{ error = 'E_DATA_DIR'; dataDirExists = $false }
    }
)

if ($results -contains $false) {
    Write-Host "smoke result=FAIL failed=$(@($results | Where-Object { -not $_ }).Count) app_log_dir=$AppLogDir"
    exit 1
}
Write-Host 'smoke result=ok'
exit 0

<#
피드 고정본(fixtures/update-feed.json·dummy-update.bin) 만드는 절차 — 5단계 T1.4 용.
버림 키로 서명해 앱 내장 공개키와 키 ID 가 달라 반드시 거부(E_UPDATE_VERIFY)되게 한다.
개인키는 임시 폴더에만 두고 레포에 넣지 않는다(만든 뒤 지운다).

  cd app
  npx tauri signer generate --ci -p throwaway -w <임시폴더>/throwaway.key
  npx tauri signer sign -f <임시폴더>/throwaway.key -p throwaway scripts/fixtures/dummy-update.bin
  # 생긴 scripts/fixtures/dummy-update.bin.sig 의 내용(base64 한 줄)을 update-feed.json 의
  # platforms."windows-x86_64"·"linux-x86_64" 두 키의 signature 에 같게 넣고 .sig 파일은 지운다. pub_date 는 서명 시각(UTC RFC3339).

feed: version "99.0.0", url = raw.githubusercontent.com/gloriouslegacy/popEditor/main/app/scripts/fixtures/dummy-update.bin
dummy-update.bin 을 바꾸면 서명도 다시 만든다(바이트가 바뀌면 키 ID 이전에 서명이 틀려 결과는 같지만 형식을 맞춰 둔다).
URL 이 main 기준이라 고정본을 처음 넣는 커밋은 main 에 직접 푸시해야 PR 의 T1.4 가 통과한다(R8).
#>
