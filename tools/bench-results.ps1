param(
    [ValidateRange(1, 200)]
    [int]$Limit = 20,
    [switch]$Details
)

$ErrorActionPreference = "Stop"
$service = Join-Path $PSScriptRoot "..\services\bench-worker"
$sql = "SELECT id, created_at, client_version, nickname, os, cpu_name, cpu_cores, ram_gb, gpu_name, gpu_driver, resolution, refresh_hz, runs FROM results ORDER BY created_at DESC LIMIT $Limit"

Push-Location $service
try {
    $raw = & wrangler d1 execute mako-bench-eu --remote --json --command $sql 2>$null
} finally {
    Pop-Location
}

$text = ($raw | Out-String)
$match = [regex]::Match($text, '(?m)^\[\s*$')
if (-not $match.Success) {
    throw "wrangler did not return JSON. Run it by hand: wrangler d1 execute mako-bench-eu --remote --command `"$sql`""
}
$rows = @(($text.Substring($match.Index) | ConvertFrom-Json)[0].results)

if ($rows.Count -eq 0) {
    Write-Output "No results yet."
    return
}

function Get-LocalTime($seconds) {
    [DateTimeOffset]::FromUnixTimeSeconds([long]$seconds).ToLocalTime().ToString("yyyy-MM-dd HH:mm")
}

$rows | ForEach-Object {
    [pscustomobject]@{
        Time    = Get-LocalTime $_.created_at
        Nick    = if ($_.nickname) { $_.nickname } else { "-" }
        Version = $_.client_version
        OS      = $_.os
        CPU     = "$($_.cpu_name) ($($_.cpu_cores) cores)"
        RAM     = "$($_.ram_gb) GB"
        GPU     = "$($_.gpu_name) / $($_.gpu_driver)"
        Screen  = "$($_.resolution) $($_.refresh_hz) Hz"
        Runs    = @($_.runs | ConvertFrom-Json).Count
    }
} | Format-Table -AutoSize

if ($Details) {
    foreach ($row in $rows) {
        Write-Output ""
        Write-Output "== $(Get-LocalTime $row.created_at)  $($row.nickname)  $($row.gpu_name)  id $($row.id)"
        $row.runs | ConvertFrom-Json | Format-Table label, render_distance, fps_avg, fps_1low, fps_01low, p99_ms, worst_ms, gpu_ms, load_s -AutoSize
    }
}
