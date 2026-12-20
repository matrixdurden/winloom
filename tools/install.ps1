# Derlenmiş winloom'u kullanıcının kendi klasörüne kurar; yönetici izni istemez.
#   powershell -ExecutionPolicy Bypass -File install.ps1 -From <winloom.exe'nin klasörü>
param([Parameter(Mandatory)][string]$From)
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\winloom'
$exe = Join-Path $dir 'winloom.exe'
$files = 'winloom.exe', 'WebView2Loader.dll'
foreach ($f in $files) {
    if (-not (Test-Path -LiteralPath (Join-Path $From $f))) { throw "bulunamadı: $(Join-Path $From $f)" }
}

# Açık kopya kendisi kapanır: değiştirdiği ayarları geri almaya vakti olur.
$running = { Get-Process winloom -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } }
if (& $running) {
    & $exe --quit
    foreach ($i in 1..60) { if (-not (& $running)) { break }; Start-Sleep -Milliseconds 250 }
    if (& $running) { throw 'winloom kapanmadı; tepsiden kapatıp yeniden dene' }
}

New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($f in $files) { Copy-Item -LiteralPath (Join-Path $From $f) -Destination $dir -Force }
Start-Process $exe
"winloom kuruldu: $exe"
