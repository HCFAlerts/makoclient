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

$html = "$s\all.html"
$imgs = ('armor-hud', 'cps', 'fps', 'potion-status', 'coordinates', 'toggle-sneak' | ForEach-Object { "<div style='text-align:center'><img src='$(([Uri]"$Root\$_.svg").AbsoluteUri)' width='110'><br><img src='$(([Uri]"$Root\$_.svg").AbsoluteUri)' width='40'></div>" }) -join ''
"<!doctype html><html><body style='margin:0;background:#151a22;display:flex;gap:36px;align-items:center;padding:20px'>$imgs</body></html>" | Set-Content $html
Remove-Item "$s\all.png" -ErrorAction SilentlyContinue
Start-Process -FilePath $b -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', "--user-data-dir=$s\edge", '--virtual-time-budget=2000', '--window-size=900,200', "--screenshot=$s\all.png", ([Uri]$html).AbsoluteUri) -Wait -WindowStyle Hidden
"done"
