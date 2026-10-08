param(
    [string]$Root = ".",
    [string]$OutputPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-Category {
    param(
        [string]$Name,
        [bool]$HasGit,
        [bool]$HasAgents,
        [bool]$HasCargo,
        [bool]$HasPackage,
        [bool]$HasPnpm
    )

    if ($Name -like ".*") { return "tooling-or-hidden" }
    if ($Name -in @("src","tests","examples","stdlib","crates","docs","scripts","configs","schemas","benches","fuzz","data","editors")) {
        return "root-product-source"
    }
    if ($Name -in @("target","dist","node_modules","tmp","artifacts")) { return "generated-or-noise" }
    if ($Name -like "tmp*" -or $Name -like "probe*") { return "generated-or-noise" }
    if ($HasGit) { return "nested-git-project" }
    if ($HasAgents) { return "project-with-local-guidance" }
    if ($HasCargo -or $HasPackage -or $HasPnpm) { return "project-candidate" }
    return "auxiliary-or-unclassified"
}

$resolvedRoot = Resolve-Path -LiteralPath $Root
$items = Get-ChildItem -LiteralPath $resolvedRoot -Directory -Force | Sort-Object Name

$rows = foreach ($item in $items) {
    $full = $item.FullName
    $hasGit = Test-Path (Join-Path $full ".git")
    $hasAgents = Test-Path (Join-Path $full "AGENTS.md")
    $hasCargo = Test-Path (Join-Path $full "Cargo.toml")
    $hasPackage = Test-Path (Join-Path $full "package.json")
    $hasPnpm = Test-Path (Join-Path $full "pnpm-workspace.yaml")
    $category = Resolve-Category -Name $item.Name -HasGit $hasGit -HasAgents $hasAgents -HasCargo $hasCargo -HasPackage $hasPackage -HasPnpm $hasPnpm

    [PSCustomObject]@{
        Name = $item.Name
        Category = $category
        HasGit = $hasGit
        HasAgents = $hasAgents
        HasCargo = $hasCargo
        HasPackage = $hasPackage
        HasPnpm = $hasPnpm
    }
}

$rows | Format-Table -AutoSize

if ($OutputPath -ne "") {
    $outputFull = Join-Path $resolvedRoot $OutputPath
    $parent = Split-Path -Parent $outputFull
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent | Out-Null
    }

    $date = Get-Date -Format "yyyy-MM-dd"
    $lines = @(
        "# Workspace Inventory",
        "",
        "Generated: $date",
        "Root: $resolvedRoot",
        "",
        "| Name | Category | Nested Git | AGENTS | Cargo.toml | package.json | pnpm-workspace.yaml |",
        "| --- | --- | --- | --- | --- | --- | --- |"
    )

    foreach ($row in $rows) {
        $lines += "| $($row.Name) | $($row.Category) | $($row.HasGit) | $($row.HasAgents) | $($row.HasCargo) | $($row.HasPackage) | $($row.HasPnpm) |"
    }

    $lines += ""
    $lines += "## Category Summary"
    $lines += ""

    $summary = $rows | Group-Object Category | Sort-Object Name
    foreach ($group in $summary) {
        $lines += "- $($group.Name): $($group.Count)"
    }

    Set-Content -LiteralPath $outputFull -Value $lines -Encoding UTF8
    Write-Host ""
    Write-Host "Wrote inventory markdown: $outputFull"
}
