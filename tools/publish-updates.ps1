param(
  [ValidateSet("stable", "experimental")]
  [string]$Channel = "stable",
  [string]$Version,
  [string]$BaseUrl = "https://updates.makoclient.com"
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$root = Split-Path $PSScriptRoot -Parent
if (-not $Version) {
  $Version = (Get-Content (Join-Path $root "crates\mako-launcher\tauri.conf.json") -Raw | ConvertFrom-Json).version
}
$release = Join-Path $root ".local\release\$Channel\$Version"
if (-not (Test-Path (Join-Path $release "latest.json"))) {
  throw "No release in $release. Build it first: tools\package-launcher-windows.ps1 -Release -Channel $Channel"
}
if (Get-ChildItem $release -Recurse -File | Where-Object { $_.Name -match "(?i)(^|[-_. ])dev([-_. ]|$)" }) {
  throw "$release contains a Dev build. Dev builds are never published."
}

function Invoke-Wrangler {
  param([string[]]$Arguments)
  & npx --yes wrangler@4 @Arguments
  if ($LASTEXITCODE -ne 0) { throw "wrangler $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
}

function Test-Older {
  param([string]$Candidate, [string]$Than)
  $candidateBase, $candidatePre = $Candidate.Split("-", 2)
  $thanBase, $thanPre = $Than.Split("-", 2)
  $order = ([version]$candidateBase).CompareTo([version]$thanBase)
  if ($order -ne 0) { return $order -lt 0 }
  return [bool]$candidatePre -and -not $thanPre
}

& npx --yes wrangler@4 whoami *> $null
if ($LASTEXITCODE -ne 0) { throw "Not logged in to Cloudflare. Run: npx wrangler login" }

$site = Join-Path $root ".local\updates-site"
if (Test-Path $site) { Remove-Item $site -Recurse -Force }
New-Item -ItemType Directory -Force $site | Out-Null

$liveVersions = @{}
foreach ($other in @("stable", "experimental") | Where-Object { $_ -ne $Channel }) {
  try {
    $live = Invoke-RestMethod "$BaseUrl/$other/latest.json" -TimeoutSec 20
  } catch {
    Write-Host "No live $other channel yet."
    continue
  }
  $liveVersions[$other] = $live.version
  $dir = Join-Path $site $other
  New-Item -ItemType Directory -Force $dir | Out-Null
  $live | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $dir "latest.json") -Encoding utf8
  foreach ($platform in $live.platforms.PSObject.Properties) {
    $url = $platform.Value.url
    if (-not $url.StartsWith("$BaseUrl/")) { throw "Unexpected artifact URL in the live $other channel: $url" }
    $file = Join-Path $site ($url.Substring($BaseUrl.Length + 1).Replace("/", "\"))
    if (-not (Test-Path $file)) {
      New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
      Invoke-WebRequest $url -OutFile $file -TimeoutSec 600
    }
  }
}

$target = Join-Path $site "$Channel\$Version"
New-Item -ItemType Directory -Force $target | Out-Null
Get-ChildItem $release -File | Where-Object { $_.Name -ne "latest.json" } | ForEach-Object {
  if ($_.Length -gt 25MB) { throw "$($_.Name) is larger than the 25 MiB Cloudflare Pages limit." }
  Copy-Item $_.FullName $target
}
Copy-Item (Join-Path $release "latest.json") (Join-Path $site "$Channel\latest.json")

if ($Channel -eq "stable") {
  $experimental = $liveVersions["experimental"]
  if (-not $experimental -or (Test-Older $experimental $Version)) {
    New-Item -ItemType Directory -Force (Join-Path $site "experimental") | Out-Null
    Copy-Item (Join-Path $release "latest.json") (Join-Path $site "experimental\latest.json") -Force
    Write-Host "The experimental channel also gets $Version."
  }
}

@"
/*/latest.json
  Cache-Control: no-cache
/*
  X-Content-Type-Options: nosniff
"@ | Set-Content (Join-Path $site "_headers") -Encoding ascii

Invoke-Wrangler @("deploy", "--config", (Join-Path $root "tools\updates-worker\wrangler.jsonc"))

Write-Host ""
Write-Host "Published $Version to the $Channel channel: $BaseUrl/$Channel/latest.json"
