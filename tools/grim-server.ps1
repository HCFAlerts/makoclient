param(
  [int]$Port = 25571,
  [string]$McVersion = "",
  [string[]]$Ops = @("Bot", "Target"),
  [switch]$AcceptEula,
  [switch]$Background,
  [switch]$Update,
  [switch]$Stop
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $root ".local\grim-server"
$pidFile = Join-Path $dir "server.pid"
$lockFile = Join-Path $dir "versions.json"
$headers = @{ "User-Agent" = "mako-client-tools (local anticheat test server)" }

function Get-RunningServer {
  if (-not (Test-Path $pidFile)) { return $null }
  $id = [int](Get-Content $pidFile -Raw).Trim()
  $p = Get-Process -Id $id -ErrorAction SilentlyContinue
  if ($p -and $p.ProcessName -like "java*") { return $p }
  Remove-Item $pidFile -Force
  return $null
}

if ($Stop) {
  $p = Get-RunningServer
  if ($p) {
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit(15000) | Out-Null
    Remove-Item $pidFile -Force -ErrorAction SilentlyContinue
    Write-Output "grim server stopped (pid $($p.Id))"
  } else {
    Write-Output "grim server is not running"
  }
  return
}

if (Get-RunningServer) { throw "grim server already running (pid $((Get-RunningServer).Id)). Stop it with: tools\grim-server.ps1 -Stop" }

New-Item -ItemType Directory -Force $dir | Out-Null
$plugins = Join-Path $dir "plugins"
New-Item -ItemType Directory -Force $plugins | Out-Null

function Get-FileHashHex($path, $algo) { (Get-FileHash $path -Algorithm $algo).Hash.ToLower() }

function Get-ModrinthPick($slug, $mc) {
  $q = "loaders=%5B%22paper%22%5D&game_versions=%5B%22$mc%22%5D"
  $all = Invoke-RestMethod "https://api.modrinth.com/v2/project/$slug/version?$q" -Headers $headers
  $pick = $all | Where-Object { $_.version_type -eq "release" } | Select-Object -First 1
  if (-not $pick) { $pick = $all | Where-Object { $_.version_type -eq "beta" } | Select-Object -First 1 }
  if (-not $pick) { throw "no release or beta of $slug for paper $mc on Modrinth" }
  $file = $pick.files | Where-Object { $_.primary } | Select-Object -First 1
  if (-not $file) { $file = $pick.files[0] }
  [pscustomobject]@{ slug = $slug; version = $pick.version_number; filename = $file.filename; url = $file.url; sha512 = $file.hashes.sha512 }
}

$wantedMc = if ($McVersion) { $McVersion } else { "1.8.8" }
$lock = $null
if ((Test-Path $lockFile) -and -not $Update) {
  $lock = Get-Content $lockFile -Raw | ConvertFrom-Json
  if ($lock.minecraft -ne $wantedMc) { $lock = $null }
}

if (-not $lock) {
  Write-Output "resolving versions"
  $grim = $null
  $grimAll = Invoke-RestMethod "https://api.modrinth.com/v2/project/grimac/version?loaders=%5B%22paper%22%5D" -Headers $headers
  $grimRel = $grimAll | Where-Object { $_.version_type -eq "release" } | Select-Object -First 1
  if (-not $grimRel) { throw "no GrimAC release found on Modrinth" }
  $paperProject = Invoke-RestMethod "https://fill.papermc.io/v3/projects/paper" -Headers $headers
  $candidates = @()
  foreach ($group in $paperProject.versions.PSObject.Properties) { $candidates += $group.Value }
  $candidates = $candidates | Where-Object { $_ -notmatch "-" }
  if ($wantedMc -ne "latest") {
    $mc = $wantedMc
    if ($grimRel.game_versions -notcontains $mc) { throw "GrimAC $($grimRel.version_number) does not list Minecraft $mc" }
  } else {
    $mc = $candidates | Where-Object { $grimRel.game_versions -contains $_ } | Select-Object -First 1
    if (-not $mc) { throw "no Paper version matches GrimAC $($grimRel.version_number)" }
  }
  $build = Invoke-RestMethod "https://fill.papermc.io/v3/projects/paper/versions/$mc/builds/latest" -Headers $headers
  if ($build.channel -ne "STABLE") { throw "latest Paper $mc build $($build.id) is $($build.channel), not STABLE" }
  $dl = $build.downloads."server:default"
  $slugs = if ($mc -like "1.8.*") { @("grimac") } else { @("grimac", "viaversion", "viabackwards", "viarewind") }
  $lock = [pscustomobject]@{
    minecraft = $mc
    paper = [pscustomobject]@{ build = $build.id; filename = $dl.name; url = $dl.url; sha256 = $dl.checksums.sha256 }
    plugins = @($slugs | ForEach-Object { Get-ModrinthPick $_ $mc })
  }
}

$paperJar = Join-Path $dir "server.jar"
$paperTag = Join-Path $dir "server.jar.sha256"
$needPaper = $true
if ((Test-Path $paperJar) -and (Test-Path $paperTag)) {
  if ((Get-Content $paperTag -Raw).Trim() -eq $lock.paper.sha256 -and (Get-FileHashHex $paperJar SHA256) -eq $lock.paper.sha256) { $needPaper = $false }
}
if ($needPaper) {
  Write-Output "downloading $($lock.paper.filename)"
  Invoke-WebRequest $lock.paper.url -OutFile $paperJar -Headers $headers
  if ((Get-FileHashHex $paperJar SHA256) -ne $lock.paper.sha256) { Remove-Item $paperJar -Force; throw "sha256 mismatch for $($lock.paper.filename)" }
  Set-Content $paperTag $lock.paper.sha256
}

foreach ($pl in $lock.plugins) {
  $jar = Join-Path $plugins $pl.filename
  $ok = (Test-Path $jar) -and ((Get-FileHashHex $jar SHA512) -eq $pl.sha512)
  if (-not $ok) {
    Write-Output "downloading $($pl.filename)"
    Invoke-WebRequest $pl.url -OutFile $jar -Headers $headers
    if ((Get-FileHashHex $jar SHA512) -ne $pl.sha512) { Remove-Item $jar -Force; throw "sha512 mismatch for $($pl.filename)" }
  }
  $prefix = ($pl.filename -replace "-\d.*$", "")
  Get-ChildItem $plugins -Filter "$prefix-*.jar" | Where-Object { $_.Name -ne $pl.filename } | Remove-Item -Force
}
$keep = @($lock.plugins | ForEach-Object { $_.filename })
Get-ChildItem $plugins -Filter "*.jar" | Where-Object { $keep -notcontains $_.Name } | Remove-Item -Force
$lock | ConvertTo-Json -Depth 5 | Set-Content $lockFile

$eula = Join-Path $dir "eula.txt"
if (-not ((Test-Path $eula) -and (Select-String -Path $eula -Pattern "eula=true" -Quiet))) {
  if (-not $AcceptEula) {
    throw "Running a server requires accepting the Minecraft EULA (https://aka.ms/MinecraftEULA). Re-run with -AcceptEula if you accept it."
  }
  Set-Content $eula "eula=true"
}

function Set-Property($file, $key, $value) {
  $lines = if (Test-Path $file) { @(Get-Content $file) } else { @() }
  $found = $false
  $out = foreach ($l in $lines) {
    if ($l -match "^\s*$([regex]::Escape($key))\s*=") { $found = $true; "$key=$value" } else { $l }
  }
  if (-not $found) { $out = @($out) + "$key=$value" }
  Set-Content $file $out
}

$props = Join-Path $dir "server.properties"
$wanted = [ordered]@{
  "server-port" = "$Port"
  "online-mode" = "false"
  "allow-flight" = "false"
  "spawn-protection" = "0"
  "generate-structures" = "false"
  "view-distance" = "6"
  "simulation-distance" = "6"
  "difficulty" = "peaceful"
  "spawn-monsters" = "false"
  "spawn-animals" = "false"
  "spawn-npcs" = "false"
  "gamemode" = "survival"
  "force-gamemode" = "true"
  "enforce-secure-profile" = "false"
  "white-list" = "false"
  "enforce-whitelist" = "false"
  "motd" = "Mako Grim test server"
  "server-ip" = "127.0.0.1"
}
foreach ($k in $wanted.Keys) { Set-Property $props $k $wanted[$k] }

function Get-OfflineUuid($player) {
  $md5 = [System.Security.Cryptography.MD5]::Create()
  $b = $md5.ComputeHash([System.Text.Encoding]::UTF8.GetBytes("OfflinePlayer:$player"))
  $b[6] = ($b[6] -band 0x0f) -bor 0x30
  $b[8] = ($b[8] -band 0x3f) -bor 0x80
  $h = ($b | ForEach-Object { $_.ToString("x2") }) -join ""
  return "$($h.Substring(0,8))-$($h.Substring(8,4))-$($h.Substring(12,4))-$($h.Substring(16,4))-$($h.Substring(20,12))"
}
$opEntries = @($Ops | ForEach-Object { [ordered]@{ uuid = (Get-OfflineUuid $_); name = $_; level = 4; bypassesPlayerLimit = $false } })
ConvertTo-Json -InputObject $opEntries | Set-Content (Join-Path $dir "ops.json")
$legacy = $lock.minecraft -like "1.8.*"
if ($legacy) {
  Set-Property $props "level-type" "FLAT"
  Set-Property $props "use-native-transport" "false"
  $flatSettings = '3;minecraft:bedrock,127*minecraft:stone,2*minecraft:dirt,minecraft:grass;1;'
} else {
  Set-Property $props "level-type" "minecraft:flat"
  $flatSettings = '{"biome":"minecraft:plains","features":false,"lakes":false,"layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:stone","height":127},{"block":"minecraft:dirt","height":2},{"block":"minecraft:grass_block","height":1}],"structure_overrides":[]}'
}
Set-Property $props "generator-settings" $flatSettings
$worldTag = Join-Path $dir "world.profile"
if (-not ((Test-Path $worldTag) -and (Get-Content $worldTag -Raw).Trim() -eq $flatSettings)) {
  foreach ($w in "world", "world_nether", "world_the_end") {
    $wp = Join-Path $dir $w
    if (Test-Path $wp) { Remove-Item $wp -Recurse -Force }
  }
  Set-Content $worldTag $flatSettings
}

$javaArgs = @("-Xms512M", "-Xmx1G")
if ($legacy) { $javaArgs += @("--add-opens", "java.base/java.nio=ALL-UNNAMED", "--add-opens", "java.base/java.lang=ALL-UNNAMED") }
$javaArgs += @("-jar", "server.jar", "nogui")
$log = Join-Path $dir "logs\latest.log"

function Start-GrimJava {
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = "java"
  $psi.Arguments = $javaArgs -join " "
  $psi.WorkingDirectory = $dir
  $psi.UseShellExecute = $true
  $psi.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden
  $p = [System.Diagnostics.Process]::Start($psi)
  $p.PriorityClass = "BelowNormal"
  Set-Content $pidFile $p.Id
  return $p
}

function Wait-ForLog($pattern, $proc, $seconds) {
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $deadline) {
    if ($proc.HasExited) { throw "server exited early (code $($proc.ExitCode)); see $log, or run without -Background to see the console" }
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern $pattern -Quiet)) { return }
    Start-Sleep -Milliseconds 500
  }
  throw "timed out after ${seconds}s waiting for '$pattern' in $log"
}

$grimConfig = Join-Path $dir "plugins\GrimAC\config.yml"
if (-not (Test-Path $grimConfig)) {
  Write-Output "first start: generating GrimAC config"
  if (Test-Path $log) { Remove-Item $log -Force }
  $p = Start-GrimJava
  try {
    Wait-ForLog "Done \(" $p 240
    $deadline = (Get-Date).AddSeconds(30)
    while (-not (Test-Path $grimConfig) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    if (-not (Test-Path $grimConfig)) { throw "GrimAC did not create $grimConfig (see $log)" }
  } finally {
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    $p.WaitForExit(15000) | Out-Null
    Remove-Item $pidFile -Force -ErrorAction SilentlyContinue
  }
}

function Set-YamlValue($file, $section, $key, $value) {
  $lines = @(Get-Content $file)
  $inSection = [string]::IsNullOrEmpty($section)
  $done = $false
  for ($i = 0; $i -lt $lines.Count; $i++) {
    $l = $lines[$i]
    if ($section) {
      if ($l -match "^$([regex]::Escape($section)):\s*$") { $inSection = $true; continue }
      if ($inSection -and $l -match "^\S" -and $l -notmatch "^#") { $inSection = $false }
    }
    $pattern = if ($section) { "^(\s+)$([regex]::Escape($key)):\s*\S+" } else { "^$([regex]::Escape($key)):\s*\S+" }
    if ($inSection -and $l -match $pattern) {
      $indent = if ($section) { $Matches[1] } else { "" }
      $lines[$i] = "${indent}${key}: $value"
      $done = $true
      break
    }
  }
  if (-not $done) { throw "key '$key' (section '$section') not found in $file; the GrimAC config layout changed" }
  Set-Content $file $lines
}

Set-YamlValue $grimConfig "verbose" "print-to-console" "true"
Set-YamlValue $grimConfig "alerts" "print-to-console" "true"
Set-YamlValue $grimConfig "" "check-for-updates" "false"
Set-YamlValue $grimConfig "" "packet-spam-threshold" "1000000"
Set-YamlValue $grimConfig "Simulation" "immediate-setback-threshold" "-1"
Set-YamlValue $grimConfig "Simulation" "max-advantage" "-1"

$punish = Join-Path $dir "plugins\GrimAC\punishments.yml"
$pl = @(Get-Content $punish) | Where-Object { $_ -notmatch '^\s*-\s*"\d+:\d+\s+(kick|ban|tempban|ipban)\b' }
$pl = $pl | ForEach-Object { $_ -replace '^(\s*-\s*")\d+:\d+(\s+\[alert\]")', '${1}1:1${2}' }
Set-Content $punish $pl

$spigot = Join-Path $dir "spigot.yml"
if (Test-Path $spigot) {
  $sp = @(Get-Content $spigot)
  $sp = $sp | ForEach-Object { if ($_ -match '^(\s+)enable-spam-exclusions:') { "$($Matches[1])enable-spam-exclusions: true" } elseif ($_ -match '^(\s+)-\s*/skill\s*$') { "$($Matches[1])- /" } else { $_ } }
  Set-Content $spigot $sp
}

if ($Background) {
  if (Test-Path $log) { Remove-Item $log -Force }
  $p = Start-GrimJava
  Write-Output "grim server $($lock.minecraft) starting on port $Port (pid $($p.Id)), log $log"
} else {
  Push-Location $dir
  try { & java @javaArgs } finally { Pop-Location }
}
