[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,

    [string]$OutputPath = "",

    [switch]$RequireParquet
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$inputResolved = (Resolve-Path -LiteralPath $InputPath).Path
if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $base = if (Test-Path -LiteralPath $inputResolved -PathType Container) {
        Join-Path $inputResolved "combined_runs.parquet"
    } else {
        [System.IO.Path]::ChangeExtension($inputResolved, ".parquet")
    }
    $OutputPath = $base
}
$outputResolved = [System.IO.Path]::GetFullPath($OutputPath)

$source = $inputResolved
if (Test-Path -LiteralPath $inputResolved -PathType Container) {
    $ndjson = Join-Path $inputResolved "combined_runs.ndjson"
    $csv = Get-ChildItem -LiteralPath $inputResolved -Recurse -Filter "*.csv" -File -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -First 1
    if (Test-Path -LiteralPath $ndjson -PathType Leaf) {
        $source = $ndjson
    } elseif ($csv) {
        $source = $csv.FullName
    } else {
        throw "No combined_runs.ndjson or CSV source found under $inputResolved"
    }
}

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) {
    $report = [ordered]@{
        schema_version = "tallow.parquet-export.v1"
        status = "dependency_missing"
        dependency = "python"
        source_path = $source
        output_path = $outputResolved
    }
    $reportPath = [System.IO.Path]::ChangeExtension($outputResolved, ".parquet_export_report.json")
    $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $reportPath -Encoding UTF8
    Write-Host "[export_run_parquet] python missing; report=$reportPath"
    if ($RequireParquet) { exit 1 }
    exit 0
}

$script = @"
import json, sys
from pathlib import Path
try:
    import pandas as pd
    import pyarrow  # noqa: F401
except Exception as exc:
    print(json.dumps({"status":"dependency_missing","error":str(exc)}))
    sys.exit(3)
src = Path(sys.argv[1])
out = Path(sys.argv[2])
if src.suffix.lower() == ".ndjson":
    rows = [json.loads(line) for line in src.read_text(encoding="utf-8").splitlines() if line.strip()]
    df = pd.json_normalize(rows)
else:
    df = pd.read_csv(src)
out.parent.mkdir(parents=True, exist_ok=True)
df.to_parquet(out, index=False)
print(json.dumps({"status":"ok","rows":int(len(df)),"columns":list(df.columns),"output":str(out)}))
"@

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("tallow_parquet_{0}.py" -f ([Guid]::NewGuid().ToString("N")))
$script | Set-Content -LiteralPath $tmp -Encoding UTF8
$raw = & $python.Source $tmp $source $outputResolved 2>&1
$exit = $LASTEXITCODE
$reportPath = [System.IO.Path]::ChangeExtension($outputResolved, ".parquet_export_report.json")

$status = if ($exit -eq 0) { "ok" } else { "failed" }
$report = [ordered]@{
    schema_version = "tallow.parquet-export.v1"
    status = $status
    source_path = $source
    output_path = $outputResolved
    raw_output = ($raw | Out-String).Trim()
}
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $reportPath -Encoding UTF8
Write-Host "[export_run_parquet] status=$status report=$reportPath"
if ($exit -ne 0 -and $RequireParquet) { exit $exit }

