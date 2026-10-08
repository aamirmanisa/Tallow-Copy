param(
    [string]$ApiExe = "E:\Nixe\tallow-search\target\release\tallow-search-api.exe",
    [string]$ApiBaseUrl = "http://127.0.0.1:3001",
    [string]$DatabaseUrl = "postgres://tallow:tallow@127.0.0.1:5432/tallow_search",
    [int]$ApiBootTimeoutSec = 20
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Section {
    param([string]$Title)
    Write-Output ""
    Write-Output ("=== {0} ===" -f $Title)
}

function Test-ListeningPort {
    param([int]$Port)
    $listen = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
    if ($null -eq $listen) {
        Write-Output ("PORT {0}: NOT_LISTENING" -f $Port)
    } else {
        foreach ($row in @($listen)) {
            Write-Output ("PORT {0}: LISTENING pid={1} addr={2}" -f $Port, $row.OwningProcess, $row.LocalAddress)
        }
    }
}

function Test-Http {
    param([string]$Url)
    try {
        $resp = Invoke-WebRequest -UseBasicParsing -Uri $Url -TimeoutSec 8
        Write-Output ("HTTP {0} {1}" -f [int]$resp.StatusCode, $Url)
    } catch {
        Write-Output ("HTTP_FAIL {0} :: {1}" -f $Url, $_.Exception.Message)
    }
}

function Test-CommandAvailable {
    param([string]$Name)
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($null -eq $cmd) {
        Write-Output ("CMD {0}: MISSING" -f $Name)
    } else {
        Write-Output ("CMD {0}: FOUND ({1})" -f $Name, $cmd.Source)
    }
}

Write-Section "Timestamp"
Write-Output ("UTC={0}" -f (Get-Date).ToUniversalTime().ToString("o"))

Write-Section "Initial Port State"
Test-ListeningPort -Port 3001
Test-ListeningPort -Port 5432

Write-Section "TCP Reachability"
foreach ($port in @(3001, 5432)) {
    $ok = Test-NetConnection -ComputerName "127.0.0.1" -Port $port -WarningAction SilentlyContinue
    Write-Output ("TCP 127.0.0.1:{0} => {1}" -f $port, $ok.TcpTestSucceeded)
}

Write-Section "API Endpoint Probe"
Test-Http -Url "$ApiBaseUrl/api/v1/health"
Test-Http -Url "$ApiBaseUrl/api/v1/presets"

Write-Section "Runtime Tooling Presence"
Test-CommandAvailable -Name "docker"
Test-CommandAvailable -Name "psql"
Test-CommandAvailable -Name "postgres"

Write-Section "Windows Services (Postgres)"
$pgServices = Get-Service | Where-Object { $_.Name -match "postgres|pgsql" -or $_.DisplayName -match "Postgre" }
if (@($pgServices).Count -eq 0) {
    Write-Output "POSTGRES_SERVICE: NONE_FOUND"
} else {
    foreach ($svc in @($pgServices)) {
        Write-Output ("SERVICE {0} status={1} start={2}" -f $svc.Name, $svc.Status, $svc.StartType)
    }
}

Write-Section "API Bootstrap Probe"
if (-not (Test-Path -LiteralPath $ApiExe)) {
    Write-Output ("API_EXE_MISSING {0}" -f $ApiExe)
    exit 2
}

$job = Start-Job -ScriptBlock {
    param($Exe, $DbUrl)
    $env:PORT = "3001"
    $env:DATABASE_URL = $DbUrl
    $env:RUST_LOG = "info"
    & $Exe 2>&1
} -ArgumentList $ApiExe, $DatabaseUrl

$finishedJob = Wait-Job -Job $job -Timeout $ApiBootTimeoutSec
if ($null -eq $finishedJob) {
    Write-Output ("API_PROCESS still_running after {0}s; stopping for probe." -f $ApiBootTimeoutSec)
    Stop-Job -Job $job
    Write-Output "API_BOOT_RESULT: RUNNING"
    $apiLog = @()
} else {
    Write-Output ("API_JOB state={0}" -f $job.State)
    Write-Output "API_BOOT_RESULT: EXITED"
    $apiLog = @(Receive-Job -Job $job -Keep *>&1)
}
Remove-Job -Job $job -Force -ErrorAction SilentlyContinue

Write-Section "API Bootstrap Logs (tail)"
if (@($apiLog).Count -eq 0) {
    Write-Output "API_LOG: (empty)"
} else {
    @($apiLog) | Select-Object -Last 40
}

Write-Section "Final Port State"
Test-ListeningPort -Port 3001
Test-ListeningPort -Port 5432
