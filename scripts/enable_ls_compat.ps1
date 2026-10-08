[CmdletBinding()]
param(
    [switch]$Quiet
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function global:ConvertTo-HumanSize {
    param(
        [Parameter(Mandatory = $true)]
        [long]$Bytes
    )

    if ($Bytes -lt 1024) {
        return ("{0} B" -f $Bytes)
    }
    if ($Bytes -lt 1MB) {
        return ("{0:N1} KB" -f ($Bytes / 1KB))
    }
    if ($Bytes -lt 1GB) {
        return ("{0:N1} MB" -f ($Bytes / 1MB))
    }
    if ($Bytes -lt 1TB) {
        return ("{0:N1} GB" -f ($Bytes / 1GB))
    }

    return ("{0:N1} TB" -f ($Bytes / 1TB))
}

function global:Invoke-LsCompat {
    [CmdletBinding()]
    param(
        [Parameter(ValueFromRemainingArguments = $true)]
        [string[]]$Arguments
    )

    $showAll = $false
    $longFormat = $false
    $humanReadable = $false
    $recurse = $false
    $paths = New-Object System.Collections.Generic.List[string]
    $treatRestAsPaths = $false

    foreach ($arg in $Arguments) {
        if ($null -eq $arg) {
            continue
        }

        if ($treatRestAsPaths) {
            $paths.Add($arg) | Out-Null
            continue
        }

        if ($arg -eq "--") {
            $treatRestAsPaths = $true
            continue
        }

        if ($arg.StartsWith("--")) {
            switch ($arg) {
                "--all" { $showAll = $true; continue }
                "--long" { $longFormat = $true; continue }
                "--human-readable" { $humanReadable = $true; continue }
                "--recursive" { $recurse = $true; continue }
            }
        }

        if ($arg.StartsWith("-") -and $arg.Length -gt 1) {
            $recognized = $true
            $flags = $arg.Substring(1).ToCharArray()
            foreach ($flag in $flags) {
                switch ($flag) {
                    "a" { $showAll = $true }
                    "l" { $longFormat = $true }
                    "h" { $humanReadable = $true }
                    "R" { $recurse = $true }
                    default { $recognized = $false }
                }
            }

            if ($recognized) {
                continue
            }
        }

        $paths.Add($arg) | Out-Null
    }

    if ($paths.Count -eq 0) {
        $paths.Add(".") | Out-Null
    }

    $gciParams = @{
        LiteralPath = $paths.ToArray()
        ErrorAction = "Stop"
    }
    if ($showAll) {
        $gciParams["Force"] = $true
    }
    if ($recurse) {
        $gciParams["Recurse"] = $true
    }

    $items = Get-ChildItem @gciParams
    if (-not $longFormat) {
        return $items
    }

    if ($humanReadable) {
        return $items | Select-Object Mode, LastWriteTime, @{
            Name = "Size"
            Expression = {
                if ($_.PSIsContainer) {
                    "-"
                }
                else {
                    ConvertTo-HumanSize -Bytes ([long]$_.Length)
                }
            }
        }, Name
    }

    return $items | Select-Object Mode, LastWriteTime, Length, Name
}

if (Test-Path Alias:ls) {
    Remove-Item Alias:ls -Force
}

Set-Alias -Name ls -Value Invoke-LsCompat -Scope Global -Force
Set-Alias -Name ll -Value Invoke-LsCompat -Scope Global -Force

if (-not $Quiet.IsPresent) {
    Write-Host "Enabled ls compatibility for this PowerShell session."
    Write-Host "Supported flags: -a, -l, -h, -R (and --all/--long/--human-readable/--recursive)."
}
