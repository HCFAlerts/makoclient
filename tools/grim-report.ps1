param(
  [string]$LogFile = "",
  [int]$FromLine = 0,
  [string]$Since = "",
  [string]$Player = "",
  [int]$First = 10
)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
if (-not $LogFile) { $LogFile = Join-Path $root ".local\grim-server\logs\latest.log" }
if (-not (Test-Path $LogFile)) { throw "log file not found: $LogFile" }

$sinceTime = $null
if ($Since) {
  $sinceTime = [TimeSpan]::Zero
  if (-not [TimeSpan]::TryParse($Since, [ref]$sinceTime)) { throw "-Since must look like HH:mm:ss, got '$Since'" }
}

$lines = @(Get-Content $LogFile -Encoding UTF8)
if ($FromLine -gt 0) { $lines = $lines | Select-Object -Skip $FromLine }

$flagPattern = '^\[(\d\d:\d\d:\d\d)\] \[[^\]]*\]: .*?(\S+) failed (\S+) \(x(\d+)\)\s*(.*)$'
$flags = New-Object System.Collections.Generic.List[object]
foreach ($l in $lines) {
  if ($l -notmatch $flagPattern) { continue }
  $time = [TimeSpan]::Parse($Matches[1])
  $who = $Matches[2]; $check = $Matches[3]; $vl = [int]$Matches[4]; $rest = $Matches[5]
  if ($sinceTime -and $time -lt $sinceTime) { continue }
  if ($Player -and $who -ne $Player) { continue }
  $verbose = ($rest -replace '\s*/gl\s+\d+\s*$', '').Trim()
  $offset = $null
  if ($check -eq "Simulation" -and $verbose -match '^-?\d*\.?\d+(?:[eE][-+]?\d+)?') {
    $offset = [double]::Parse($verbose.Split(" ")[0], [Globalization.CultureInfo]::InvariantCulture)
  }
  $flags.Add([pscustomobject]@{ Line = ($l -replace '[^ -~]', '>'); Player = $who; Check = $check; Vl = $vl; Offset = $offset })
}

Write-Output "log: $LogFile"
if ($FromLine -gt 0) { Write-Output "from line: $FromLine" }
if ($Since) { Write-Output "since: $Since" }

if ($flags.Count -eq 0) {
  Write-Output "flags: 0"
  exit 0
}

Write-Output "flags: $($flags.Count)"
Write-Output ""
Write-Output "flags per check:"
$flags | Group-Object Check | Sort-Object Count -Descending | ForEach-Object {
  Write-Output ("  {0,-28} {1,6}" -f $_.Name, $_.Count)
}

$offsets = @($flags | Where-Object { $null -ne $_.Offset } | ForEach-Object { $_.Offset })
Write-Output ""
if ($offsets.Count -gt 0) {
  $max = ($offsets | Measure-Object -Maximum).Maximum
  $avg = ($offsets | Measure-Object -Average).Average
  Write-Output ("simulation offset: max {0:F6}, avg {1:F6} ({2} samples)" -f $max, $avg, $offsets.Count)
} else {
  Write-Output "simulation offset: no Simulation flags"
}

Write-Output ""
Write-Output "first $First flag lines:"
$flags | Select-Object -First $First | ForEach-Object { Write-Output "  $($_.Line)" }
exit 1
