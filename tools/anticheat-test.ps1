param(
  [string[]]$Scenarios = @(),
  [int]$Port = 25571,
  [int]$Seconds = 20,
  [string]$Name = "Bot",
  [string]$TargetName = "Target",
  [string]$Toolchain = "",
  [switch]$AcceptEula,
  [switch]$KeepRunning,
  [switch]$SkipWorld
)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $root ".local\grim-server"
$log = Join-Path $dir "logs\latest.log"
$pidFile = Join-Path $dir "server.pid"
$runs = Join-Path $dir "runs"
$routes = Join-Path $PSScriptRoot "anticheat"
New-Item -ItemType Directory -Force $runs | Out-Null
$serverScript = Join-Path $PSScriptRoot "grim-server.ps1"
$reportScript = Join-Path $PSScriptRoot "grim-report.ps1"
$basic = @("idle", "walk", "sprint", "sprint-jump", "strafe-circle", "sneak-edge", "stairs", "jump-spam", "swing")

if ($Scenarios.Count -eq 0) {
  $Scenarios = @($basic) + @(Get-ChildItem (Join-Path $routes "scenarios") -Filter "*.route" | ForEach-Object { $_.BaseName } | Sort-Object)
}

function Test-ServerRunning {
  if (-not (Test-Path $pidFile)) { return $false }
  $id = [int](Get-Content $pidFile -Raw).Trim()
  $p = Get-Process -Id $id -ErrorAction SilentlyContinue
  return [bool]($p -and $p.ProcessName -like "java*")
}

function Get-TargetDir {
  if ($env:CARGO_TARGET_DIR) { return $env:CARGO_TARGET_DIR }
  return (Join-Path $root "target")
}

function Invoke-Report($marker, $player) {
  $text = (& $reportScript -FromLine $marker -Player $player | Out-String)
  $count = 0
  if ($text -match "flags: (\d+)") { $count = [int]$Matches[1] }
  $checks = ([regex]::Matches($text, "(?m)^  (\w+)\s+(\d+)\s*$") | ForEach-Object { "$($_.Groups[1].Value)=$($_.Groups[2].Value)" }) -join " "
  [pscustomobject]@{ Text = $text; Count = $count; Checks = $checks }
}

$startedHere = $false
if (-not (Test-ServerRunning)) {
  $serverArgs = @{ Background = $true; Port = $Port }
  if ($AcceptEula) { $serverArgs.AcceptEula = $true }
  & $serverScript @serverArgs
  $startedHere = $true
}

$exitCode = 0
$targetProc = $null
$secondProc = $null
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
    $cargoPrefix = @(if ($Toolchain) { $Toolchain })
    $ErrorActionPreference = "Continue"
    & cargo @cargoPrefix build -q -p mako-client 2>&1 | Out-Host
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($buildExit -ne 0) { throw "cargo build -p mako-client failed" }
    $exe = Join-Path (Get-TargetDir) "debug\mako-client.exe"
    if (-not (Test-Path $exe)) { throw "client not found: $exe" }

    function Start-Client($player, $clientArgs, $outFile) {
      $all = @("--connect", "localhost:$Port", "--name", $player, "--headless") + $clientArgs
      $all = @($all | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } })
      $p = Start-Process -FilePath $exe -ArgumentList $all -PassThru -WindowStyle Hidden -RedirectStandardOutput $outFile -RedirectStandardError ($outFile + ".err")
      $p.PriorityClass = "BelowNormal"
      return $p
    }

    if (-not $SkipWorld) {
      Write-Output "building the test world"
      $out = Join-Path $runs "world.client.log"
      $p = Start-Client $Name @("--bot-route", (Join-Path $routes "world.route")) $out
      $p.WaitForExit()
      if ($p.ExitCode -ne 0) { throw "world builder client failed (exit $($p.ExitCode)); see $out.err" }
      Start-Sleep -Seconds 2
    }

    $rows = @()
    foreach ($s in $Scenarios) {
      Write-Output "scenario: $s"
      $routeFile = Join-Path $routes "scenarios\$s.route"
      $isRoute = Test-Path $routeFile
      $targetRoute = $null
      $secondRoute = $null
      if ($isRoute) {
        $header = Select-String -Path $routeFile -Pattern '^#\s*target:\s*(\S+)' | Select-Object -First 1
        if ($header) { $targetRoute = Join-Path $routes "targets\$($header.Matches[0].Groups[1].Value).route" }
        $header = Select-String -Path $routeFile -Pattern '^#\s*target2:\s*(\S+)' | Select-Object -First 1
        if ($header) { $secondRoute = Join-Path $routes "targets\$($header.Matches[0].Groups[1].Value).route" }
      }
      $marker = @(Get-Content $log -Encoding UTF8).Count
      $clientOut = Join-Path $runs "$s.client.log"
      $targetOut = Join-Path $runs "$s.target.log"
      $targetProc = $null
      if ($targetRoute) {
        if (-not (Test-Path $targetRoute)) { throw "target route not found: $targetRoute" }
        $targetProc = Start-Client $TargetName @("--bot-route", $targetRoute, "--seconds", "120") $targetOut
        Start-Sleep -Seconds 6
      }
      $secondProc = $null
      if ($secondRoute) {
        if (-not (Test-Path $secondRoute)) { throw "target route not found: $secondRoute" }
        $secondProc = Start-Client "${TargetName}2" @("--bot-route", $secondRoute, "--seconds", "120") (Join-Path $runs "$s.target2.log")
        Start-Sleep -Seconds 6
      }
      $clientArgs = if ($isRoute) { @("--bot-route", $routeFile) } else { @("--bot", $s, "--seconds", "$Seconds") }
      $p = Start-Client $Name $clientArgs $clientOut
      $p.WaitForExit()
      $clientExit = $p.ExitCode
      if ($targetProc) {
        if (-not $targetProc.HasExited) { Stop-Process -Id $targetProc.Id -Force -ErrorAction SilentlyContinue }
        $targetProc = $null
      }
      if ($secondProc) {
        if (-not $secondProc.HasExited) { Stop-Process -Id $secondProc.Id -Force -ErrorAction SilentlyContinue }
        $secondProc = $null
      }
      Start-Sleep -Seconds 3

      $botReport = Invoke-Report $marker $Name
      Set-Content (Join-Path $runs "$s.report.txt") $botReport.Text
      $tgtReport = [pscustomobject]@{ Count = 0; Checks = ""; Text = "" }
      if ($targetRoute) {
        $tgtReport = Invoke-Report $marker $TargetName
        Set-Content (Join-Path $runs "$s.target-report.txt") $tgtReport.Text
      }
      if ($secondRoute) {
        $secondReport = Invoke-Report $marker "${TargetName}2"
        Set-Content (Join-Path $runs "$s.target2-report.txt") $secondReport.Text
        $tgtReport = [pscustomobject]@{ Count = $tgtReport.Count + $secondReport.Count; Checks = "$($tgtReport.Checks) ${TargetName}2:$($secondReport.Checks)"; Text = $tgtReport.Text }
      }

      $actions = ""
      if (Test-Path $clientOut) {
        $line = Select-String -Path $clientOut -Pattern "route actions: (.*)$" | Select-Object -First 1
        if ($line) { $actions = $line.Matches[0].Groups[1].Value }
      }
      $failed = $clientExit -ne 0
      $total = $botReport.Count + $tgtReport.Count
      $status = if ($failed) { "CLIENT ERROR" } elseif ($total -gt 0) { "FLAGGED" } else { "clean" }
      if ($failed) { $exitCode = [Math]::Max($exitCode, 2) } elseif ($total -gt 0) { $exitCode = [Math]::Max($exitCode, 1) }
      $rows += [pscustomobject]@{ Scenario = $s; Status = $status; BotFlags = $botReport.Count; BotChecks = $botReport.Checks; TargetFlags = $tgtReport.Count; TargetChecks = $tgtReport.Checks; Actions = $actions }
    }
  } finally {
    Pop-Location
  }

  Write-Output ""
  $rows | Format-Table -AutoSize -Wrap | Out-String -Width 250 | Write-Output
  Write-Output "per-scenario client logs and reports: $runs"
} finally {
  if ($targetProc -and -not $targetProc.HasExited) { Stop-Process -Id $targetProc.Id -Force -ErrorAction SilentlyContinue }
  if ($secondProc -and -not $secondProc.HasExited) { Stop-Process -Id $secondProc.Id -Force -ErrorAction SilentlyContinue }
  if ($startedHere -and -not $KeepRunning) {
    & $serverScript -Stop
  } elseif ($KeepRunning) {
    Write-Output "server left running; stop it with: tools\grim-server.ps1 -Stop"
  }
}
exit $exitCode
