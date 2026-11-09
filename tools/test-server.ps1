param(
  [string]$Version = "1.8.9",
  [int]$Port = 25570,
  [switch]$AcceptEula,
  [switch]$Background
)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $root ".local\test-server\$Version"
New-Item -ItemType Directory -Force $dir | Out-Null
$jar = Join-Path $dir "server.jar"

if (-not (Test-Path $jar)) {
  $local = Join-Path $env:APPDATA ".minecraft\versions\$Version\$Version.json"
  if (Test-Path $local) {
    $meta = Get-Content $local -Raw | ConvertFrom-Json
  } else {
    $manifest = Invoke-RestMethod "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
    $entry = $manifest.versions | Where-Object { $_.id -eq $Version } | Select-Object -First 1
    if (-not $entry) { throw "unknown version $Version" }
    $meta = Invoke-RestMethod $entry.url
  }
  $server = $meta.downloads.server
  Invoke-WebRequest $server.url -OutFile $jar
  $hash = (Get-FileHash $jar -Algorithm SHA1).Hash.ToLower()
  if ($hash -ne $server.sha1) { Remove-Item $jar; throw "sha1 mismatch for server.jar" }
}

$eula = Join-Path $dir "eula.txt"
if (-not ((Test-Path $eula) -and (Select-String -Path $eula -Pattern "eula=true" -Quiet))) {
  if (-not $AcceptEula) {
    throw "Running a server requires accepting the Minecraft EULA (https://aka.ms/MinecraftEULA). Re-run with -AcceptEula if you accept it."
  }
  Set-Content $eula "eula=true"
}

$props = Join-Path $dir "server.properties"
if (-not (Test-Path $props)) {
  @(
    "server-port=$Port",
    "online-mode=false",
    "allow-flight=true",
    "spawn-protection=0",
    "level-type=FLAT",
    "generate-structures=false",
    "view-distance=6",
    "spawn-monsters=false",
    "motd=Mako test server"
  ) | Set-Content $props
}

$java = @("-Xms512M", "-Xmx1G", "-jar", "server.jar", "nogui")
if ($Background) {
  $p = Start-Process java -ArgumentList $java -WorkingDirectory $dir -WindowStyle Hidden -PassThru `
    -RedirectStandardOutput (Join-Path $dir "stdout.log") -RedirectStandardError (Join-Path $dir "stderr.log")
  $p.PriorityClass = "BelowNormal"
  Set-Content (Join-Path $dir "server.pid") $p.Id
  Write-Output "server $Version starting on port $Port (pid $($p.Id)), logs in $dir"
} else {
  Push-Location $dir
  try { & java @java } finally { Pop-Location }
}
