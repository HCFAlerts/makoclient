param(
  [string[]]$Scenarios = @("idle", "walk", "sprint", "sprint-jump", "strafe-circle", "sneak-edge", "stairs", "jump-spam"),
  [int]$Port = 25571,
  [int]$Seconds = 20,
  [string]$Name = "Bot",
  [switch]$AcceptEula,
  [switch]$KeepRunning
)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $root ".local\grim-server"
$log = Join-Path $dir "logs\latest.log"
$pidFile = Join-Path $dir "server.pid"
$runs = Join-Path $dir "runs"
New-Item -ItemType Directory -Force $runs | Out-Null
$serverScript = Join-Path $PSScriptRoot "grim-server.ps1"
$reportScript = Join-Path $PSScriptRoot "grim-report.ps1"

function Test-ServerRunning {
  if (-not (Test-Path $pidFile)) { return $false }
  $id = [int](Get-Content $pidFile -Raw).Trim()
  $p = Get-Process -Id $id -ErrorAction SilentlyContinue
  return [bool]($p -and $p.ProcessName -like "java*")
}

$startedHere = $false
if (-not (Test-ServerRunning)) {
  $serverArgs = @{ Background = $true; Port = $Port }
  if ($AcceptEula) { $serverArgs.AcceptEula = $true }
  & $serverScript @serverArgs
  $startedHere = $true
}

$exitCode = 0
try {
  Write-Output "waiting for the server to finish loading"
  $deadline = (Get-Date).AddSeconds(240)
  while ($true) {
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern "Done \(" -Quiet)) { break }
    if ((Get-Date) -gt $deadline) { throw "timed out waiting for 'Done' in $log" }
    if (-not (Test-ServerRunning)) { throw "server stopped while starting; see $log" }
    Start-Sleep -Seconds 1
  }

  Push-Location $root
  try {
    $ErrorActionPreference = "Continue"
    & cargo build -q -p mako-client 2>&1 | Out-Host
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($buildExit -ne 0) { throw "cargo build -p mako-client failed" }

    $botSupported = [bool](Select-String -Path (Join-Path $root "crates\mako-client\src\*.rs") -Pattern '"--bot"' -Quiet)
    if ($botSupported) {
      $plan = $Scenarios | ForEach-Object { [pscustomobject]@{ Name = $_; Args = @("--bot", $_, "--seconds", "$Seconds") } }
    } else {
      Write-Output "client has no --bot yet: running a plain join instead"
      $plan = @([pscustomobject]@{ Name = "plain"; Args = @("--seconds", "15") })
    }

    $rows = @()
    foreach ($s in $plan) {
      Write-Output "scenario: $($s.Name)"
      $marker = @(Get-Content $log -Encoding UTF8).Count
      $clientOut = Join-Path $runs "$($s.Name).client.log"
      $clientArgs = @("run", "-q", "-p", "mako-client", "--", "--connect", "localhost:$Port", "--name", $Name, "--headless") + $s.Args
      $ErrorActionPreference = "Continue"
      & cargo @clientArgs *> $clientOut
      $clientExit = $LASTEXITCODE
      $ErrorActionPreference = "Stop"
      Start-Sleep -Seconds 3

      $reportText = (& $reportScript -FromLine $marker -Player $Name | Out-String)
      $reportExit = $LASTEXITCODE
      Set-Content (Join-Path $runs "$($s.Name).report.txt") $reportText

      $flagCount = 0
      if ($reportText -match "flags: (\d+)") { $flagCount = [int]$Matches[1] }
      $checks = ([regex]::Matches($reportText, "(?m)^  (\w+)\s+(\d+)\s*$") | Select-Object -First 3 | ForEach-Object { "$($_.Groups[1].Value)=$($_.Groups[2].Value)" }) -join " "
      $maxOffset = ""
      if ($reportText -match "max ([\d.]+)") { $maxOffset = $Matches[1] }

      $status = if ($clientExit -ne 0) { "CLIENT ERROR" } elseif ($reportExit -ne 0) { "FLAGGED" } else { "clean" }
      if ($clientExit -ne 0) { $exitCode = [Math]::Max($exitCode, 2) } elseif ($reportExit -ne 0) { $exitCode = [Math]::Max($exitCode, 1) }
      $rows += [pscustomobject]@{ Scenario = $s.Name; Status = $status; Flags = $flagCount; MaxOffset = $maxOffset; Checks = $checks }
    }
  } finally {
    Pop-Location
  }

  Write-Output ""
  $rows | Format-Table -AutoSize | Out-String | Write-Output
  Write-Output "per-scenario client logs and reports: $runs"
} finally {
  if ($startedHere -and -not $KeepRunning) {
    & $serverScript -Stop
  } elseif ($KeepRunning) {
    Write-Output "server left running; stop it with: tools\grim-server.ps1 -Stop"
  }
}
exit $exitCode
