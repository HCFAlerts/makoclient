$ErrorActionPreference = 'Stop'
(Get-Process -Id $PID).PriorityClass = 'Idle'

$gaming = Get-Process VALORANT-Win64-Shipping, RobloxPlayerBeta -ErrorAction SilentlyContinue |
    Where-Object { $_.MainWindowTitle }
if ($gaming) {
    Write-Host 'founder is gaming, run later'
    exit 2
}

$jobs = if ($env:MAKO_VERIFY_JOBS) { $env:MAKO_VERIFY_JOBS } else { "4" }
$minFps = if ($env:MAKO_VERIFY_MIN_FPS) { [double]$env:MAKO_VERIFY_MIN_FPS } else { 1000 }
$toolchain = if ($env:MAKO_VERIFY_TOOLCHAIN) { "+$($env:MAKO_VERIFY_TOOLCHAIN)" } else { $null }

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Get-ChildItem Env: | Where-Object { $_.Name -like 'MAKO_*' } | ForEach-Object {
    Remove-Item "Env:$($_.Name)"
}

$seconds = 5

$cargo = @('build', '--release', '-j', $jobs, '-p', 'mako-client', '--features', 'mako-client/dev')
if ($toolchain) { $cargo = @($toolchain) + $cargo }
& cargo @cargo
if ($LASTEXITCODE -ne 0) { Write-Host 'FAIL build'; exit 1 }

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$exe = Join-Path $targetDir 'release\mako-client.exe'
if (-not (Test-Path $exe)) { Write-Host "FAIL missing $exe"; exit 1 }

$results = Join-Path $env:APPDATA 'mako-client\benchmark\results'
$started = Get-Date
$process = Start-Process $exe -ArgumentList @('--benchmark', '--seconds', "$seconds", '--warmup', '3', '--size', '1280x720') -PassThru -Wait -NoNewWindow
$exitCode = $process.ExitCode

$json = $null
if (Test-Path $results) {
    $json = Get-ChildItem $results -Filter 'benchmark-*.json' |
        Where-Object { $_.LastWriteTime -ge $started.AddSeconds(-1) } |
        Sort-Object LastWriteTime | Select-Object -Last 1
}

$failed = $false
function Check($name, $ok, $detail) {
    $mark = if ($ok) { 'PASS' } else { 'FAIL' }
    Write-Host "$mark $name ($detail)"
    if (-not $ok) { $script:failed = $true }
}

Check 'client exit code' ($exitCode -eq 0) "exit $exitCode"
if (-not $json) {
    Check 'result json written' $false 'no new file in the results folder'
    exit 1
}
$report = Get-Content $json.FullName -Raw | ConvertFrom-Json
if ($report.error) {
    Check 'benchmark ran' $false "$($report.error)"
    exit 1
}

$visible = [int]$report.world.visible_sections
$quads = [int64]$report.world.drawn_quads
$draws = [int]$report.world.draw_calls
$fps = [double]$report.result.fps
$occluded = [int]$report.world.occluded_sections
Check 'terrain sections visible >= 50' ($visible -ge 50) "$visible"
Check 'terrain quads > 10000' ($quads -gt 10000) "$quads"
Check 'draw calls >= 1' ($draws -ge 1) "$draws"
Check "FPS >= $minFps" ($fps -ge $minFps) ('{0:N0}' -f $fps)
$shot = $report.screenshot
$varied = [double]$report.screenshot_varied_percent
Check 'screenshot saved' ($shot -and (Test-Path $shot)) "$shot"
Check 'screenshot is not one flat colour (>= 5 % differ)' ($varied -ge 5) ('{0:N1} %' -f $varied)

if ($failed) { Write-Host "result: $($json.FullName)"; exit 1 }

$kquads = [math]::Round($quads / 1000)
Write-Host "Verified: benchmark $seconds s, $visible sections ($occluded occluded), ${kquads}k quads, $($draws) draw calls, $('{0:N0}' -f $fps) FPS, screenshot ok"
exit 0
