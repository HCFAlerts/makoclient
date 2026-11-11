param(
  [ValidateSet("stable", "experimental")]
  [string]$Channel = "stable",
  [string]$Version,
  [string]$Project = "mako-updates",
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

function Invoke-Wrangler {
  param([string[]]$Arguments)
  & npx --yes wrangler@4 @Arguments
  if ($LASTEXITCODE -ne 0) { throw "wrangler $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
}

& npx --yes wrangler@4 whoami *> $null
if ($LASTEXITCODE -ne 0) { throw "Not logged in to Cloudflare. Run: npx wrangler login" }

$site = Join-Path $root ".local\updates-site"
if (Test-Path $site) { Remove-Item $site -Recurse -Force }
New-Item -ItemType Directory -Force $site | Out-Null

foreach ($other in @("stable", "experimental") | Where-Object { $_ -ne $Channel }) {
  try {
    $live = Invoke-RestMethod "$BaseUrl/$other/latest.json" -TimeoutSec 20
  } catch {
    Write-Host "No live $other channel yet."
    continue
  }
  $dir = Join-Path $site $other
  New-Item -ItemType Directory -Force $dir | Out-Null
  $live | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $dir "latest.json") -Encoding utf8
  foreach ($platform in $live.platforms.PSObject.Properties) {
    $url = $platform.Value.url
    if (-not $url.StartsWith("$BaseUrl/$other/")) { throw "Unexpected artifact URL in the live $other channel: $url" }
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

@"
/*/latest.json
  Cache-Control: no-cache
/*
  X-Content-Type-Options: nosniff
"@ | Set-Content (Join-Path $site "_headers") -Encoding ascii

$projects = & npx --yes wrangler@4 pages project list 2>$null | Out-String
if ($projects -notmatch [regex]::Escape($Project)) {
  Invoke-Wrangler @("pages", "project", "create", $Project, "--production-branch", "main")
}
Invoke-Wrangler @("pages", "deploy", $site, "--project-name", $Project, "--branch", "main", "--commit-dirty=true")

Write-Host ""
Write-Host "Published $Version to the $Channel channel: $BaseUrl/$Channel/latest.json"
