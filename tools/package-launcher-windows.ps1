param(
  [switch]$Installer
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root ".local\launcher-windows"
$config = Get-Content (Join-Path $root "crates\mako-launcher\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $config.version
$name = "MakoClient-$version-windows-x64"

function Invoke-Checked {
  param([string]$File, [string[]]$Arguments)
  & $File @Arguments
  if ($LASTEXITCODE -ne 0) { throw "$File $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
}

Push-Location $root
try {
  $metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
  if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed" }
  $target = $metadata.target_directory
  if ($target -match "\s") {
    $target = Join-Path $env:LOCALAPPDATA "mako-client-build"
    if ($target -match "\s") { throw "Set CARGO_TARGET_DIR to a path without spaces; windres cannot build from $target" }
    $env:CARGO_TARGET_DIR = $target
    Write-Host "Target path contains a space; building in $target"
  }
  Invoke-Checked cargo @("build", "--release", "-p", "mako-client", "-p", "mako-launcher")
  $release = Join-Path $target "release"

  $stage = Join-Path $out $name
  $zip = Join-Path $out "$name.zip"
  if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
  New-Item -ItemType Directory -Force $stage | Out-Null
  foreach ($binary in @("mako-launcher.exe", "mako-client.exe")) {
    Copy-Item (Join-Path $release $binary) $stage
  }
  $loader = Join-Path $release "WebView2Loader.dll"
  if (Test-Path $loader) { Copy-Item $loader $stage }
  Copy-Item (Join-Path $root "THIRD_PARTY_NOTICES.md") $stage

  $objdump = Get-Command objdump -ErrorAction SilentlyContinue
  if ($objdump) {
    $system32 = Join-Path $env:SystemRoot "System32"
    foreach ($binary in @("mako-launcher.exe", "mako-client.exe")) {
      $imports = & $objdump.Source -p (Join-Path $stage $binary) |
        Select-String "DLL Name: (.+)" | ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
      foreach ($dll in $imports | Sort-Object -Unique) {
        $known = $dll -like "api-ms-win-*" -or (Test-Path (Join-Path $system32 $dll)) -or (Test-Path (Join-Path $stage $dll))
        if (-not $known) { throw "$binary depends on $dll, which is neither part of Windows nor in the package." }
      }
    }
  }

  if (Test-Path $zip) { Remove-Item $zip -Force }
  Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
  Write-Host "Portable folder: $stage"
  Write-Host "Portable zip: $zip"

  if ($Installer) {
    if (-not (Get-Command cargo-tauri -ErrorAction SilentlyContinue)) {
      throw "Install the Tauri CLI first: cargo install tauri-cli --version ^2 --locked"
    }
    $client = (Join-Path $release "mako-client.exe").Replace("\", "/")
    $override = Join-Path $out "tauri.windows.json"
    @{
      bundle = @{
        active = $true
        targets = @("nsis")
        resources = @{ $client = "mako-client.exe" }
        windows = @{ nsis = @{ installMode = "currentUser" } }
      }
    } | ConvertTo-Json -Depth 6 | Set-Content $override -Encoding utf8
    $crate = Join-Path $root "crates\mako-launcher"
    $manifest = Join-Path $crate "Cargo.toml"
    $manifestText = [IO.File]::ReadAllText($manifest)
    Push-Location $crate
    try {
      Invoke-Checked cargo @("tauri", "build", "--bundles", "nsis", "--config", $override)
    } finally {
      Pop-Location
      [IO.File]::WriteAllText($manifest, $manifestText)
    }
    $setup = Get-ChildItem (Join-Path $release "bundle\nsis") -Filter "*-setup.exe" |
      Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $installerPath = Join-Path $out "$name-setup.exe"
    Copy-Item $setup.FullName $installerPath -Force
    Write-Host "Installer: $installerPath"
  }
} finally {
  Pop-Location
}
