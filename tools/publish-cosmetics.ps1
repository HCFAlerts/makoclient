param(
  [Parameter(Mandatory = $true, ParameterSetName = "Publish", Position = 0)]
  [string]$Folder,
  [Parameter(Mandatory = $true, ParameterSetName = "Remove")]
  [string]$Remove,
  [int]$FrameMs,
  [switch]$DryRun,
  [string]$Bucket = "mako-cosmetics",
  [string]$BaseUrl = "https://updates.makoclient.com"
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$MaxTextureBytes = 64KB
$MaxHdBytes = 8MB
$MaxHdFrames = 256
$FrontWidth = 150
$FrontHeight = 240
$MaxFrameMs = 10000
$MaxCapes = 256

$root = Split-Path $PSScriptRoot -Parent
$work = Join-Path $root ".local\cosmetics"
New-Item -ItemType Directory -Force $work | Out-Null

function Invoke-Wrangler {
  param([string[]]$Arguments)
  & npx --yes wrangler@4 @Arguments
  if ($LASTEXITCODE -ne 0) { throw "wrangler $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
}

function Test-Item {
  param([string]$Item)
  return $Item -cmatch "^[a-z0-9_]{1,64}$" -and $Item -ne "beta" -and $Item -ne "none"
}

function Test-Text {
  param([string]$Name, [AllowEmptyString()][string]$Text, [int]$Max)
  if ($Text.Length -gt $Max) { throw "$Name is longer than $Max characters." }
  if ($Text -match "\p{Cc}") { throw "$Name contains a control character." }
}

function Get-Sha256 {
  param([string]$Path)
  return (Get-FileHash -Algorithm SHA256 $Path).Hash.ToLowerInvariant()
}

function Read-UInt32 {
  param([byte[]]$Bytes, [int]$At)
  return ([uint32]$Bytes[$At] -shl 24) -bor ([uint32]$Bytes[$At + 1] -shl 16) -bor ([uint32]$Bytes[$At + 2] -shl 8) -bor [uint32]$Bytes[$At + 3]
}

function Read-Png {
  param([string]$Path, [long]$MaxBytes)
  $file = Get-Item $Path
  if ($file.Length -gt $MaxBytes) { throw "$($file.Name) is $($file.Length) bytes; the limit is $MaxBytes." }
  $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
  if ($bytes.Length -lt 33 -or [BitConverter]::ToString($bytes, 0, 8) -ne "89-50-4E-47-0D-0A-1A-0A") { throw "$($file.Name) is not a PNG." }
  if ([System.Text.Encoding]::ASCII.GetString($bytes, 12, 4) -ne "IHDR") { throw "$($file.Name) has no IHDR chunk." }
  $text = @{}
  $latin1 = [System.Text.Encoding]::GetEncoding(28591)
  $at = 8
  while ($at + 12 -le $bytes.Length) {
    $length = Read-UInt32 $bytes $at
    $type = [System.Text.Encoding]::ASCII.GetString($bytes, $at + 4, 4)
    $data = $at + 8
    if ($data + $length + 4 -gt $bytes.Length) { throw "$($file.Name) is cut off." }
    if (($type -eq "tEXt" -or $type -eq "iTXt") -and $length -gt 0) {
      $chunk = [byte[]]$bytes[$data..($data + $length - 1)]
      $zero = [Array]::IndexOf($chunk, [byte]0)
      if ($zero -gt 0) {
        $key = $latin1.GetString($chunk, 0, $zero)
        if ($type -eq "tEXt") {
          $text[$key] = $latin1.GetString($chunk, $zero + 1, $chunk.Length - $zero - 1)
        } elseif ($chunk[$zero + 1] -eq 0) {
          $rest = $zero + 3
          for ($skip = 0; $skip -lt 2; $skip++) { $rest = [Array]::IndexOf($chunk, [byte]0, $rest) + 1 }
          if ($rest -gt 0) { $text[$key] = [System.Text.Encoding]::UTF8.GetString($chunk, $rest, $chunk.Length - $rest) }
        }
      }
    }
    if ($type -eq "IEND") { break }
    $at = $data + $length + 4
  }
  return [pscustomobject]@{
    Path = $file.FullName
    Width = Read-UInt32 $bytes 16
    Height = Read-UInt32 $bytes 20
    Text = $text
    Sha256 = Get-Sha256 $file.FullName
  }
}

function Get-LiveCatalog {
  try {
    $raw = (Invoke-WebRequest "$BaseUrl/cosmetics/catalog.json" -TimeoutSec 20 -Headers @{ "Cache-Control" = "no-cache" }).Content
  } catch {
    $status = $_.Exception.Response.StatusCode.value__
    if ($status -eq 404) {
      Write-Host "No live catalog yet; starting a new one."
      return [pscustomobject]@{ version = 1; capes = @() }
    }
    throw
  }
  if ($raw -is [byte[]]) { $raw = [System.Text.Encoding]::UTF8.GetString($raw) }
  $catalog = $raw | ConvertFrom-Json
  if ($catalog.version -ne 1) { throw "The live catalog has version $($catalog.version); this script writes version 1." }
  return $catalog
}

$catalog = Get-LiveCatalog
$capes = @($catalog.capes)
$uploads = @()

if ($PSCmdlet.ParameterSetName -eq "Remove") {
  if (-not ($capes | Where-Object { $_.item -ceq $Remove })) { throw "The live catalog has no cape $Remove." }
  $capes = @($capes | Where-Object { $_.item -cne $Remove })
  Write-Host "Removing $Remove from the catalog. Its files stay in R2, so clients that cached them keep working."
} else {
  $Folder = (Resolve-Path $Folder).Path
  $meta = Get-Content (Join-Path $Folder "cape.json") -Raw -Encoding utf8 | ConvertFrom-Json
  $item = [string]$meta.item
  if (-not (Test-Item $item)) { throw "item '$item' must be 1 to 64 characters of a-z, 0-9 and _, and not 'beta' or 'none'." }
  $label = ([string]$meta.label).Trim()
  if (-not $label) { throw "label is empty." }
  Test-Text "label" $label 40
  $hint = [string]$meta.hint
  $locked = [string]$meta.locked
  $about = [string]$meta.about
  Test-Text "hint" $hint 120
  Test-Text "locked" $locked 120
  Test-Text "about" $about 600
  $order = if ($null -ne $meta.order) { [long]$meta.order } else { 1000 }

  $texture = Read-Png (Join-Path $Folder "texture.png") $MaxTextureBytes
  if ($texture.Width -ne 64 -or $texture.Height -ne 32) { throw "texture.png is $($texture.Width) x $($texture.Height); it must be 64 x 32." }
  $uploads += $texture

  $entry = [ordered]@{
    item = $item
    label = $label
    hint = $hint
    locked = $locked
    about = $about
    order = $order
    texture = [ordered]@{ sha256 = $texture.Sha256 }
  }

  $hdPath = Join-Path $Folder "hd.png"
  if (Test-Path $hdPath) {
    $hd = Read-Png $hdPath $MaxHdBytes
    if ($hd.Width % $FrontWidth -ne 0 -or $hd.Height % $FrontHeight -ne 0) {
      throw "hd.png is $($hd.Width) x $($hd.Height); it must be a grid of $FrontWidth x $FrontHeight frames (tools/cape-frames.py --scale 15)."
    }
    $frames = ($hd.Width / $FrontWidth) * ($hd.Height / $FrontHeight)
    if ($frames -lt 1 -or $frames -gt $MaxHdFrames) { throw "hd.png has $frames frames; the limit is $MaxHdFrames." }
    $ms = if ($FrameMs) { $FrameMs } elseif ($hd.Text.ContainsKey("frame_ms")) { [int]$hd.Text["frame_ms"] } else { 0 }
    if ($ms -lt 1 -or $ms -gt $MaxFrameMs) { throw "hd.png needs a frame_ms text chunk (tools/cape-frames.py writes it) or -FrameMs, from 1 to $MaxFrameMs." }
    $entry.hd = [ordered]@{ sha256 = $hd.Sha256; frame_ms = $ms }
    $uploads += $hd
    Write-Host "HD art: $frames frames, $ms ms each."
  }

  $replaced = [bool]($capes | Where-Object { $_.item -ceq $item })
  $capes = @($capes | Where-Object { $_.item -cne $item }) + [pscustomobject]$entry
  if ($capes.Count -gt $MaxCapes) { throw "The catalog would have $($capes.Count) capes; clients read at most $MaxCapes." }
  if ($replaced) { Write-Host "Replacing $item in the catalog." } else { Write-Host "Adding $item to the catalog." }
}

$next = [ordered]@{
  version = 1
  capes = @($capes | Sort-Object @{ Expression = { [long]$_.order } }, @{ Expression = { $_.item } })
}
$catalogFile = Join-Path $work "catalog.json"
[System.IO.File]::WriteAllText($catalogFile, ($next | ConvertTo-Json -Depth 8), [System.Text.UTF8Encoding]::new($false))
if ((Get-Item $catalogFile).Length -gt 256KB) { throw "catalog.json is larger than the 256 KiB clients accept." }

if ($DryRun) {
  Get-Content $catalogFile
  Write-Host ""
  Write-Host "Dry run: nothing was uploaded. The new catalog is in $catalogFile."
  return
}

& npx --yes wrangler@4 whoami *> $null
if ($LASTEXITCODE -ne 0) { throw "Not logged in to Cloudflare. Run: npx wrangler login" }

foreach ($upload in $uploads) {
  Invoke-Wrangler @("r2", "object", "put", "$Bucket/cosmetics/files/$($upload.Sha256).png", "--file", $upload.Path, "--content-type", "image/png", "--remote")
}
Invoke-Wrangler @("r2", "object", "put", "$Bucket/cosmetics/catalog.json", "--file", $catalogFile, "--content-type", "application/json", "--remote")

Write-Host ""
Write-Host "Published the catalog: $BaseUrl/cosmetics/catalog.json"
Write-Host "Clients load it at their next start."
