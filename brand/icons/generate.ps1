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

function New-Icon($name, $g, $inner, $ox = 1, $oy = 1.5, [switch]$Game) {
  $rects = ($g | ForEach-Object { $c, $r = $_.Split(','); "<rect x=`"$c`" y=`"$r`" width=`"1`" height=`"1`"/>" }) -join ''
  $svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 16 16`">`n  <g transform=`"translate($ox $oy)`">`n    <g fill=`"#eef4fa`" shape-rendering=`"crispEdges`">$rects</g>`n    <g fill=`"none`" stroke=`"#eef4fa`" stroke-width=`"0.4`" stroke-linecap=`"round`" stroke-linejoin=`"round`">`n$inner`n    </g>`n  </g>`n</svg>`n"
  Set-Content "$Root\$name.svg" $svg -NoNewline
  $big = "$s\$name-big.png"
  Remove-Item $big -ErrorAction SilentlyContinue
  Start-Process -FilePath $b -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', "--user-data-dir=$s\edge", '--default-background-color=00000000', '--virtual-time-budget=1000', '--window-size=512,512', "--screenshot=$big", ([Uri]"$Root\$name.svg").AbsoluteUri) -Wait -WindowStyle Hidden
  $src = [System.Drawing.Image]::FromFile($big)
  $sizes = 24, 48, 96, 256
  if ($Game) { $sizes = @(16) + $sizes }
  foreach ($z in $sizes) {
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
Add-Rows $sp @{ 0 = @(9, 10); 1 = @(9, 10); 3 = @(8, 11); 4 = @(6..10); 5 = @(5, 7); 6 = @(7); 7 = @(6); 8 = @(5, 7, 8); 9 = @(4, 9); 10 = @(2, 3, 9); 11 = @(9, 10) }
New-Icon 'toggle-sprint' $sp '      <path d="M0.4 3.5H3.4M-0.4 5.5H3.2M0.4 7.5H2.8"/>' 1.5 2

$fl = New-Grid
Add-Rows $fl @{ 0 = @(6, 7); 1 = @(6, 7); 3 = @(5..8); 4 = @(4, 6, 7, 9); 5 = @(4, 6, 7, 9); 6 = @(6, 7); 7 = @(5, 8); 8 = @(5, 8); 9 = @(5, 8) }
New-Icon 'freelook' $fl '      <path d="M0.8 9.6A6.2 2 0 0 0 13.2 9.6A6.2 2 0 0 0 9.8 7.81M4.2 7.81A6.2 2 0 0 0 0.8 9.6M9.2 10.5L10.4 11.3L9.3 12.1"/>' 1 1.5

$pg = New-Grid
Add-Box $pg 0 9 2 12; Add-Box $pg 4 6 6 12; Add-Box $pg 8 3 10 12; Add-Box $pg 12 0 14 12
New-Icon 'ping' $pg '' 0.5 1.5

$dr = New-Grid
Add-Rows $dr @{ 0 = @(4..9); 1 = @(5..8); 2 = @(6, 7) }
Add-Box $dr 0 4 13 10
New-Icon 'direction' $dr '      <path d="M7 5.6V9.4M4.6 6.8V9.4M9.4 6.8V9.4M2.3 7.8V9.4M11.7 7.8V9.4"/>' 1 2

$ch = New-Grid
Add-Fill $ch 6 1 6 4; Add-Fill $ch 6 8 6 11; Add-Fill $ch 1 6 4 6; Add-Fill $ch 8 6 11 6
New-Icon 'custom-crosshair' $ch '' 1.5 1.5

$zm = New-Grid
Add-Rows $zm @{ 0 = @(3, 4, 5); 1 = @(1, 2, 6, 7); 2 = @(1, 7); 3 = @(0, 8); 4 = @(0, 8); 5 = @(0, 8); 6 = @(1, 7); 7 = @(1, 2, 6, 7); 8 = @(3, 4, 5, 8); 9 = @(8, 9, 10); 10 = @(9, 10, 11); 11 = @(10, 11, 12); 12 = @(11, 12) }
New-Icon 'zoom' $zm '      <path d="M3 4.5H6M4.5 3V6"/>' 1.5 1.5

$ic = New-Grid
Add-Rows $ic @{ 0 = @(6, 7); 1 = @(4, 5, 8, 9); 2 = @(2, 3, 10, 11); 3 = @(0, 1, 12, 13); 4 = @(0, 2, 3, 10, 11, 13); 5 = @(0, 4, 5, 8, 9, 13); 6 = @(0, 6, 7, 13); 7 = @(0, 13); 8 = @(0, 13); 9 = @(0, 1, 12, 13); 10 = @(2, 3, 10, 11); 11 = @(4, 5, 8, 9); 12 = @(6, 7) }
New-Icon 'item-counter' $ic '      <path d="M7 7.2V11.8"/>' 1 1.5

$pt = New-Grid
Add-Rows $pt @{ 0 = @(2..11); 1 = @(3, 10); 2 = @(3, 10); 3 = @(4, 9); 4 = @(5, 8); 5 = @(6, 7); 6 = @(6, 7); 7 = @(6, 7); 8 = @(5, 8); 9 = @(4, 9); 10 = @(3, 10); 11 = @(3, 10); 12 = @(2..11) }
Add-Rows $pt @{ 10 = @(6, 7); 11 = @(4..9) }
New-Icon 'playtime' $pt '      <path d="M4.6 3.1H9.4M7 8.4V9.6"/>' 1 1.5

$sw = New-Grid
Add-Box $sw 5 0 8 1; Add-Rows $sw @{ 2 = @(6, 7, 11, 12); 3 = @(5, 6, 7, 8, 11, 12); 4 = @(3, 4, 9, 10); 5 = @(2, 11); 6 = @(2, 11); 7 = @(2, 11); 8 = @(2, 11); 9 = @(2, 11); 10 = @(2, 11); 11 = @(3, 4, 9, 10); 12 = @(5..8) }
New-Icon 'stopwatch' $sw '      <path d="M7 8L9.1 5.9"/><circle cx="7" cy="8" r="0.45" fill="#eef4fa"/>' 1 1.5

$dc = New-Grid
Add-Box $dc 1 2 12 12; Add-Fill $dc 4 0 4 3; Add-Fill $dc 9 0 9 3; Add-Rows $dc @{ 5 = @(1..12) }
New-Icon 'day-counter' $dc '      <circle cx="4" cy="7.9" r="0.45" fill="#eef4fa"/><circle cx="7" cy="7.9" r="0.45" fill="#eef4fa"/><circle cx="10" cy="7.9" r="0.45" fill="#eef4fa"/><circle cx="4" cy="10.4" r="0.45" fill="#eef4fa"/><circle cx="7" cy="10.4" r="0.45" fill="#eef4fa"/><circle cx="10" cy="10.4" r="0.7"/>' 1 1.5

$cd = New-Grid
Add-Box $cd 1 0 12 11
New-Icon 'cooldowns' $cd '      <path d="M7 6V2.6A3.4 3.4 0 1 1 3.6 6Z"/>' 1 2

$hi = New-Grid
Add-Rows $hi @{ 0 = @(3, 4, 9, 10); 1 = @(2, 5, 8, 11); 2 = @(2, 6, 7, 11); 3 = @(3, 10); 4 = @(4, 9); 5 = @(5, 8); 6 = @(6, 7) }
Add-Box $hi 1 8 12 12; Add-Fill $hi 3 10 8 10
New-Icon 'health-indicator' $hi '' 1 1.5
$cb = New-Grid
Add-Rows $cb @{ 0 = @(11, 12); 1 = @(10, 11); 2 = @(9, 10); 3 = @(8, 9); 4 = @(7, 8); 5 = @(2, 6, 7); 6 = @(3, 5, 6); 7 = @(4); 8 = @(3, 5); 9 = @(2, 6) }
Add-Fill $cb 0 10 1 11
New-Icon 'combo' $cb '      <path d="M1.2 1.2L2.3 2.3M3.8 0.2V1.6M0.2 3.8H1.6"/>' 1.5 2

$sb = New-Grid
Add-Box $sb 2 0 11 12; Add-Rows $sb @{ 2 = @(5..8); 5 = @(4, 5, 6, 7, 9); 7 = @(4, 5, 6, 7, 9); 9 = @(4, 5, 6, 7, 9) }
New-Icon 'scoreboard' $sb '' 1 1.5

$tb = New-Grid
Add-Fill $tb 0 0 2 2; Add-Fill $tb 0 5 2 7; Add-Fill $tb 0 10 2 12; Add-Rows $tb @{ 1 = @(5..13); 6 = @(5..13); 11 = @(5..13) }
New-Icon 'tab-list' $tb '' 1 1.5

$ct = New-Grid
Add-Box $ct 0 0 13 9; Add-Rows $ct @{ 10 = @(3, 5); 11 = @(3, 4); 3 = @(3..10); 6 = @(3..7) }
[void]$ct.Remove('4,9')
New-Icon 'chat' $ct '' 1 2

$tt = New-Grid
Add-Rows $tt @{ 0 = @(1..12); 1 = @(1, 12); 2 = @(1..5 + 8..12); 3 = @(5, 8); 4 = @(5, 8); 5 = @(5, 8); 6 = @(5, 8); 7 = @(5, 8); 8 = @(5, 8); 9 = @(5, 8); 10 = @(5, 8); 11 = @(5, 8); 12 = @(5..8) }
New-Icon 'titles' $tt '' 1 1.5

$bb = New-Grid
Add-Rows $bb @{ 0 = @(2, 6, 7, 11); 1 = @(2, 3, 5, 8, 10, 11); 2 = @(2, 4, 9, 11); 3 = @(2, 11); 4 = @(2..11) }
Add-Box $bb 0 7 13 10; Add-Fill $bb 1 8 8 9
New-Icon 'boss-bar' $bb '' 1 2.5
$sm = New-Grid
for ($r = 1; $r -le 11; $r++) { $e = [Math]::Min($r - 1, 11 - $r); Add-Cell $sm 0 $r; Add-Cell $sm $e $r; Add-Cell $sm 7 $r; Add-Cell $sm (7 + $e) $r }
New-Icon 'speedometer' $sm '' 1.5 1.5

$st = New-Grid
$in = { param($x, $y) for ($k = 0; $k -le 20; $k++) { $q = $k / 20; $mx = 9.2 + $q * (4.2 - 9.2); $my = 4.4 + $q * (8.8 - 4.4); $rr = 4.0 * (1 - $q) + 0.8 * $q; if ([Math]::Pow($x + 0.5 - $mx, 2) + [Math]::Pow($y + 0.5 - $my, 2) -le $rr * $rr) { return $true } }; $false }
for ($c = 0; $c -le 13; $c++) { for ($r = 0; $r -le 12; $r++) { if ((& $in $c $r) -and (-not (& $in ($c - 1) $r) -or -not (& $in ($c + 1) $r) -or -not (& $in $c ($r - 1)) -or -not (& $in $c ($r + 1)))) { Add-Cell $st $c $r } } }
Add-Rows $st @{ 9 = @(3); 10 = @(0, 2); 11 = @(0, 1); 12 = @(1, 2) }
New-Icon 'saturation' $st '      <path d="M8.6 2.4Q10.6 1.9 11.4 3.9"/>' 1 1.5

$cp = New-Grid
Add-Rows $cp @{ 0 = @(4..8); 1 = @(2, 3, 9, 10); 2 = @(1, 11); 3 = @(1, 11); 4 = @(0, 12); 5 = @(0, 12); 6 = @(0, 12); 7 = @(0, 12); 8 = @(0, 12); 9 = @(1, 11); 10 = @(1, 11); 11 = @(2, 3, 9, 10); 12 = @(4..8) }
$in = { param($x, $y) $u = (($x - 6) - ($y - 6)) / 2; $v = (($x - 6) + ($y - 6)) / 2; [Math]::Abs($u) / 3.7 + [Math]::Abs($v) / 1.8 -le 1 }
for ($c = 0; $c -le 12; $c++) { for ($r = 0; $r -le 12; $r++) { if (& $in $c $r) { $u = ($c - $r) / 2; if ($u -ge 0 -or -not (& $in ($c - 1) $r) -or -not (& $in ($c + 1) $r) -or -not (& $in $c ($r - 1)) -or -not (& $in $c ($r + 1))) { Add-Cell $cp $c $r } } } }
New-Icon 'compass' $cp '      <path d="M6.5 1.4V2.4M6.5 10.6V11.6M1.4 6.5H2.4M10.6 6.5H11.6"/>' 1.5 1.5

$iv = New-Grid
foreach ($c in 0, 4, 8, 12) { Add-Fill $iv $c 0 $c 8 }
foreach ($r in 0, 4, 8) { Add-Fill $iv 0 $r 12 $r }
Add-Rows $iv @{ 1 = @(2); 2 = @(1, 3); 3 = @(2); 5 = @(11); 6 = @(10); 7 = @(9) }
New-Icon 'inventory-hud' $iv '' 1.5 3.5

$lf = New-Grid
Add-Rows $lf @{ 1 = @(6); 2 = @(5, 7); 3 = @(4, 7, 9); 4 = @(3, 8, 9); 5 = @(2, 9); 6 = @(1, 9); 7 = @(1, 9); 8 = @(0, 9); 9 = @(0, 9); 10 = @(1, 8); 11 = @(2..7) }
New-Icon 'low-fire' $lf '      <path d="M4.8 10.8Q2.6 9.8 4.6 6.4Q5.4 8.4 6.8 9.2Q7 10.8 4.8 10.8Z"/><path d="M12.2 4V11.4M10.6 9.8L12.2 11.4L13.8 9.8"/>' 0.8 1.5

$vb = New-Grid
Add-Rows $vb @{ 0 = @(6); 1 = @(4, 5, 7, 8); 2 = @(3, 5, 7, 9, 10); 3 = @(3, 5, 7, 9, 11); 4 = @(0, 1, 3, 5, 7, 9, 11); 5 = @(0, 2, 3, 11); 6 = @(1, 3, 11); 7 = @(2, 11); 8 = @(3, 10); 9 = @(4, 9); 10 = @(4, 9); 11 = @(4, 9); 12 = @(4, 9) }
New-Icon 'view-model' $vb '' 1 1.5
$lh = New-Grid
Add-Rows $lh @{ 0 = @(0, 1, 2, 11, 12, 13); 1 = @(0, 13); 2 = @(0, 13); 9 = @(0, 13); 10 = @(0, 13); 11 = @(0, 1, 2, 11, 12, 13) }
Add-Rows $lh @{ 3 = @(4, 5, 8, 9); 4 = @(3, 4, 5, 6, 7, 10); 5 = @(3, 4, 5, 6, 10); 6 = @(4, 5, 6, 9); 7 = @(5, 6, 8); 8 = @(6, 7) }
New-Icon 'low-health' $lh '' 1 2

$ck = New-Grid
Add-Rows $ck @{ 0 = @(1, 2, 11, 12); 1 = @(0, 1, 2, 11, 12, 13); 2 = @(0, 1, 5, 6, 7, 8, 12, 13); 3 = @(3, 4, 9, 10); 4 = @(2, 11); 5 = @(2, 11); 6 = @(2, 11); 7 = @(2, 11); 8 = @(2, 11); 9 = @(2, 11); 10 = @(3, 4, 9, 10); 11 = @(4, 5, 6, 7, 8, 9); 12 = @(3, 10) }
New-Icon 'clock' $ck '      <path d="M7 7.2L5.1 5.8M7 7.2L9.6 5.4"/><circle cx="7" cy="7.2" r="0.45" fill="#eef4fa"/>' 1 1.5

$sa = New-Grid
Add-Box $sa 0 0 13 4; Add-Box $sa 0 4 13 8; Add-Box $sa 0 8 13 12
Add-Rows $sa @{ 2 = @(2, 6, 7, 8, 9, 10, 11); 6 = @(2, 6, 7, 8, 9, 10, 11); 10 = @(2, 6, 7, 8, 9, 10, 11) }
New-Icon 'server-address' $sa '' 1 1.5

$me = New-Grid
Add-Box $me 0 0 13 7; Add-Fill $me 2 2 3 4; Add-Fill $me 6 2 7 4; Add-Fill $me 10 2 11 4
Add-Rows $me @{ 8 = @(1, 3, 5, 8, 10, 12); 9 = @(1, 3, 5, 8, 10, 12) }
New-Icon 'memory' $me '' 1 3

$i2 = New-Grid
Add-Box $i2 1 0 12 11
Add-Rows $i2 @{ 2 = @(6, 7); 3 = @(5, 8); 4 = @(4, 9); 5 = @(4, 9); 6 = @(5, 8); 7 = @(6, 7) }
New-Icon 'items-2d' $i2 '' 1 2 -Game

$ip = New-Grid
Add-Fill $ip 6 0 7 4
Add-Rows $ip @{ 2 = @(4, 9); 3 = @(5, 8); 7 = @(3..10); 8 = @(2, 11); 9 = @(3..10); 11 = @(0..13) }
New-Icon 'item-physics' $ip '' 1 2 -Game

$ks = New-Grid
Add-Fill $ks 7 0 7 12; Add-Fill $ks 0 4 0 8; Add-Fill $ks 13 3 13 9
Add-Rows $ks @{ 1 = @(6, 11); 2 = @(5, 12); 3 = @(4, 10); 4 = @(1..3 + 11); 5 = @(11); 6 = @(11); 7 = @(11); 8 = @(1..3 + 11); 9 = @(4, 10); 10 = @(5, 12); 11 = @(6, 11) }
New-Icon 'kill-sounds' $ks '' 1 1 -Game

$nt = New-Grid
Add-Box $nt 0 0 13 4
Add-Rows $nt @{ 2 = @(3, 4) + (6..10); 6 = @(5..8); 7 = @(5, 8); 8 = @(5, 8); 9 = @(5..8); 10 = @(4, 9); 11 = @(3, 10); 12 = @(3..10) }
New-Icon 'nametag' $nt '' 1 1 -Game

$ab = New-Grid
Add-Box $ab 0 8 13 12; Add-Fill $ab 4 9 4 11; Add-Fill $ab 9 9 9 11
Add-Rows $ab @{ 1 = @(2..11); 3 = @(4..9); 10 = @(6, 7) }
New-Icon 'action-bar' $ab '' 1 1 -Game

$batch = 'armor-hud', 'keystrokes', 'cps', 'fps', 'potion-status', 'coordinates', 'toggle-sneak', 'toggle-sprint', 'freelook', 'ping', 'direction', 'custom-crosshair', 'zoom', 'item-counter', 'playtime', 'stopwatch', 'day-counter', 'cooldowns', 'health-indicator', 'combo', 'scoreboard', 'chat', 'tab-list', 'titles', 'boss-bar', 'speedometer', 'saturation', 'compass', 'inventory-hud', 'low-fire', 'view-model', 'low-health', 'clock', 'server-address', 'memory', 'items-2d', 'item-physics', 'kill-sounds', 'nametag', 'action-bar'
$html = "$s\batch.html"
$imgs = ($batch | ForEach-Object { $u = ([Uri]"$Root\$_.svg").AbsoluteUri; $q = ([Uri]"$Root\$_-24.png").AbsoluteUri; "<div style='text-align:center;width:130px'><img src='$u' width='110'><div style='display:flex;justify-content:center;align-items:center;gap:14px;height:56px'><img src='$u' width='48'><img src='$q' width='24'></div><div style='color:#7d8796;font:11px sans-serif;margin-top:6px'>$_</div></div>" }) -join ''
$w = 20 + [Math]::Min($batch.Count, 7) * 150; $h = 20 + [Math]::Ceiling($batch.Count / 7) * 220
"<!doctype html><html><body style='margin:0;background:#151a22;display:flex;flex-wrap:wrap;gap:20px;align-items:flex-start;padding:20px;width:$($w - 40)px'>$imgs</body></html>" | Set-Content $html
Remove-Item "$s\batch.png" -ErrorAction SilentlyContinue
Start-Process -FilePath $b -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', "--user-data-dir=$s\edge", '--virtual-time-budget=2000', "--window-size=$w,$h", "--screenshot=$s\batch.png", ([Uri]$html).AbsoluteUri) -Wait -WindowStyle Hidden
"done"
