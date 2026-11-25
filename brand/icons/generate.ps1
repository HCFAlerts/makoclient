param([string]$Root)
Add-Type -AssemblyName System.Drawing
$s = Join-Path $env:TEMP 'mako-icons'; New-Item -ItemType Directory -Force $s | Out-Null
$b = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"

function New-Grid { New-Object 'System.Collections.Generic.HashSet[string]' }
function Add-Cell($g, $c, $r) { [void]$g.Add("$c,$r") }
function Add-Box($g, $c0, $r0, $c1, $r1) {
  for ($c = $c0; $c -le $c1; $c++) { Add-Cell $g $c $r0; Add-Cell $g $c $r1 }
  for ($r = $r0; $r -le $r1; $r++) { Add-Cell $g $c0 $r; Add-Cell $g $c1 $r }
}
function Add-Fill($g, $c0, $r0, $c1, $r1) { for ($c = $c0; $c -le $c1; $c++) { for ($r = $r0; $r -le $r1; $r++) { Add-Cell $g $c $r } } }
function Add-Rows($g, $rows) { foreach ($r in $rows.Keys) { foreach ($c in $rows[$r]) { Add-Cell $g $c $r } } }

function New-Icon($name, $g, $inner, $ox = 1, $oy = 1.5) {
  $rects = ($g | ForEach-Object { $c, $r = $_.Split(','); "<rect x=`"$c`" y=`"$r`" width=`"1`" height=`"1`"/>" }) -join ''
  $svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 16 16`">`n  <g transform=`"translate($ox $oy)`">`n    <g fill=`"#eef4fa`" shape-rendering=`"crispEdges`">$rects</g>`n    <g fill=`"none`" stroke=`"#eef4fa`" stroke-width=`"0.4`" stroke-linecap=`"round`" stroke-linejoin=`"round`">`n$inner`n    </g>`n  </g>`n</svg>`n"
  Set-Content "$Root\$name.svg" $svg -NoNewline
  $big = "$s\$name-big.png"
  Remove-Item $big -ErrorAction SilentlyContinue
  Start-Process -FilePath $b -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', "--user-data-dir=$s\edge", '--default-background-color=00000000', '--virtual-time-budget=1000', '--window-size=512,512', "--screenshot=$big", ([Uri]"$Root\$name.svg").AbsoluteUri) -Wait -WindowStyle Hidden
  $src = [System.Drawing.Image]::FromFile($big)
  foreach ($z in 24, 48, 96, 256) {
    $bmp = New-Object System.Drawing.Bitmap $z, $z
    $gr = [System.Drawing.Graphics]::FromImage($bmp)
    $gr.InterpolationMode = 'HighQualityBicubic'; $gr.PixelOffsetMode = 'HighQuality'
    $gr.DrawImage($src, 0, 0, $z, $z); $gr.Dispose()
    $bmp.Save("$Root\$name-$z.png", [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  }
  $src.Dispose()
  Copy-Item $big "$Root\$name-512.png" -Force
}

$p = New-Grid
Add-Box $p 5 0 8 1
Add-Rows $p @{ 2 = @(5, 8); 3 = @(5, 8); 4 = @(5, 8); 5 = @(4, 9); 6 = @(3, 10); 7 = @(2, 11); 8 = @(2, 11); 9 = @(2, 11); 10 = @(2, 11); 11 = @(3, 10); 12 = @(4, 5, 6, 7, 8, 9) }
New-Icon 'potion-status' $p '      <path d="M3.1 8.6Q5 7.8 7 8.6T10.9 8.6"/><circle cx="5.9" cy="10.4" r="0.45"/><circle cx="8.2" cy="9.9" r="0.35"/>'

$c = New-Grid
Add-Rows $c @{ 0 = @(5, 6, 7, 8); 1 = @(3, 4, 9, 10); 2 = @(2, 11); 3 = @(2, 11); 4 = @(2, 11); 5 = @(2, 11); 6 = @(3, 10); 7 = @(4, 9); 8 = @(4, 9); 9 = @(5, 8); 10 = @(5, 8); 11 = @(6, 7) }
New-Icon 'coordinates' $c '      <circle cx="7" cy="4.4" r="1.6"/>' 1 2

$t = New-Grid
Add-Rows $t @{ 6 = @(2..11); 7 = @(1, 12); 8 = @(0, 13); 9 = @(0, 13); 10 = @(1, 12); 11 = @(2..11) }
Add-Fill $t 8 8 11 9; Add-Fill $t 9 7 10 10
New-Icon 'toggle-sneak' $t '      <path d="M4.5 0.5V4.3M3 2.9L4.5 4.4L6 2.9"/>' 1 1

$sp = New-Grid
Add-Rows $sp @{ 6 = @(2..11); 7 = @(1, 12); 8 = @(0, 13); 9 = @(0, 13); 10 = @(1, 12); 11 = @(2..11) }
Add-Fill $sp 8 8 11 9; Add-Fill $sp 9 7 10 10
New-Icon 'toggle-sprint' $sp '      <path d="M2.4 0.5L4.5 2.6L2.4 4.7M5.7 0.5L7.8 2.6L5.7 4.7"/>' 1 1

$fl = New-Grid
Add-Rows $fl @{ 4 = @(4..9); 5 = @(2, 3, 10, 11); 6 = @(1, 12); 7 = @(0, 13); 8 = @(0, 13); 9 = @(1, 12); 10 = @(2, 3, 10, 11); 11 = @(4..9) }
Add-Fill $fl 6 7 7 8
New-Icon 'freelook' $fl '      <circle cx="7" cy="8" r="2.1"/><path d="M3.2 2.8Q7 -0.6 10.8 2.8M9.2 2.9L10.8 2.8L10.9 1.2"/>' 1 1

$pg = New-Grid
Add-Box $pg 0 9 2 12; Add-Box $pg 4 6 6 12; Add-Box $pg 8 3 10 12; Add-Box $pg 12 0 14 12
New-Icon 'ping' $pg '' 0.5 1.5

$dr = New-Grid
Add-Rows $dr @{ 0 = @(4..9); 1 = @(5..8); 2 = @(6, 7) }
Add-Box $dr 0 4 13 10
New-Icon 'direction' $dr '      <path d="M7 5.6V9.4M4.6 6.8V9.4M9.4 6.8V9.4M2.3 7.8V9.4M11.7 7.8V9.4"/>' 1 2

$ch = New-Grid
Add-Rows $ch @{ 0 = @(4..8); 1 = @(2, 3, 9, 10); 2 = @(1, 11); 3 = @(1, 11); 4 = @(0, 12); 5 = @(0, 12); 6 = @(0, 12); 7 = @(0, 12); 8 = @(0, 12); 9 = @(1, 11); 10 = @(1, 11); 11 = @(2, 3, 9, 10); 12 = @(4..8) }
Add-Fill $ch 6 2 6 4; Add-Fill $ch 6 8 6 10; Add-Fill $ch 2 6 4 6; Add-Fill $ch 8 6 10 6; Add-Cell $ch 6 6
New-Icon 'custom-crosshair' $ch '' 1.5 1.5

$zm = New-Grid
Add-Rows $zm @{ 0 = @(3, 4, 5); 1 = @(1, 2, 6, 7); 2 = @(1, 7); 3 = @(0, 8); 4 = @(0, 8); 5 = @(0, 8); 6 = @(1, 7); 7 = @(1, 2, 6, 7); 8 = @(3, 4, 5, 8); 9 = @(8, 9, 10); 10 = @(9, 10, 11); 11 = @(10, 11, 12); 12 = @(11, 12) }
New-Icon 'zoom' $zm '      <path d="M3 4.5H6M4.5 3V6"/>' 1.5 1.5

$batch = 'toggle-sprint', 'freelook', 'ping', 'direction', 'custom-crosshair', 'zoom'
$html = "$s\batch.html"
$imgs = ($batch | ForEach-Object { $u = ([Uri]"$Root\$_.svg").AbsoluteUri; $q = ([Uri]"$Root\$_-24.png").AbsoluteUri; "<div style='text-align:center;width:130px'><img src='$u' width='110'><div style='display:flex;justify-content:center;align-items:center;gap:14px;height:56px'><img src='$u' width='48'><img src='$q' width='24'></div><div style='color:#7d8796;font:11px sans-serif;margin-top:6px'>$_</div></div>" }) -join ''
"<!doctype html><html><body style='margin:0;background:#151a22;display:flex;gap:20px;align-items:flex-start;padding:20px'>$imgs</body></html>" | Set-Content $html
Remove-Item "$s\batch.png" -ErrorAction SilentlyContinue
Start-Process -FilePath $b -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', "--user-data-dir=$s\edge", '--virtual-time-budget=2000', "--window-size=$(40 + $batch.Count * 150),260", "--screenshot=$s\batch.png", ([Uri]$html).AbsoluteUri) -Wait -WindowStyle Hidden
"done"