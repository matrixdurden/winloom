# winloom'u kurar ya da günceller:
#
#   irm https://github.com/matrixdurden/winloom/raw/main/install.ps1 | iex
#
# Son yayını indirir, SHA-256 özetini doğrular, %LOCALAPPDATA%\Programs\winloom'a kurar ve başlatır.
# Yönetici izni istemez; Geçici klasörde iz bırakmaz. Yerel bir derlemeyi kurmak için önce
# $env:WINLOOM_FROM = '<winloom.exe'nin klasörü>' verilir (make install böyle yapar).

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell 5.1 kendiliğinden eski TLS'i deneyebilir.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $tr = (Get-UICulture).TwoLetterISOLanguageName -eq 'tr'
    function Say([string]$en, [string]$tr_) { if ($tr) { $tr_ } else { $en } }

    $repo = 'matrixdurden/winloom'
    $package = 'winloom-windows-x64.zip'
    $dir = Join-Path $env:LOCALAPPDATA 'Programs\winloom'
    $exe = Join-Path $dir 'winloom.exe'
    $files = 'winloom.exe', 'WebView2Loader.dll'
    $work = Join-Path ([IO.Path]::GetTempPath()) "winloom-kurulum-$PID"

    try {
        if ($env:WINLOOM_FROM) {
            $from = $env:WINLOOM_FROM
        } else {
            New-Item -ItemType Directory -Force $work | Out-Null
            $base = "https://github.com/$repo/releases/latest/download"
            $zip = Join-Path $work $package
            $sums = Join-Path $work 'SHA256SUMS'
            Write-Host (Say 'Downloading winloom...' 'winloom indiriliyor...')
            Invoke-WebRequest "$base/$package" -OutFile $zip -UseBasicParsing
            Invoke-WebRequest "$base/SHA256SUMS" -OutFile $sums -UseBasicParsing
            $line = Get-Content $sums | Where-Object { ($_ -split '\s+')[-1].TrimStart('*') -eq $package } | Select-Object -First 1
            $want = if ($line) { ($line -split '\s+')[0] } else { '' }
            if (-not $want -or (Get-FileHash $zip -Algorithm SHA256).Hash -ne $want) {
                throw (Say 'the download could not be verified; nothing was installed' 'indirilen dosya doğrulanamadı; hiçbir şey kurulmadı')
            }
            $from = Join-Path $work 'paket'
            Expand-Archive $zip -DestinationPath $from -Force
        }
        foreach ($f in $files) {
            if (-not (Test-Path -LiteralPath (Join-Path $from $f))) { throw ((Say 'missing: ' 'bulunamadı: ') + (Join-Path $from $f)) }
        }

        # Açık kopya kendisi kapanır: modüllerin değiştirdiğini geri almaya vakti olur.
        $running = { @(Get-Process winloom -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) }
        if ((& $running).Count) {
            Write-Host (Say 'Closing the running winloom...' 'Açık winloom kapatılıyor...')
            # --quit 1.0'dan önceki winloom'da yoktu; onu açardı.
            $major = 0
            [void][int]::TryParse(((Get-Item $exe).VersionInfo.ProductVersion -split '\.')[0], [ref]$major)
            if ($major -ge 1) {
                & $exe --quit
                foreach ($i in 1..60) { if (-not (& $running).Count) { break }; Start-Sleep -Milliseconds 250 }
            }
            # Kapanmayan (ya da eski sürüm) zorla kapatılır.
            & $running | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep -Milliseconds 500
        }

        New-Item -ItemType Directory -Force $dir | Out-Null
        foreach ($f in $files) {
            $to = Join-Path $dir $f
            Copy-Item -LiteralPath (Join-Path $from $f) -Destination $to -Force
            Unblock-File -LiteralPath $to -ErrorAction SilentlyContinue
        }
        Start-Process $exe
        Write-Host (Say 'winloom is installed. It is in the Start menu, and it keeps itself up to date.' 'winloom kuruldu. Başlat menüsünde; kendini güncel tutar.') -ForegroundColor Green
    } catch {
        Write-Host ((Say 'winloom could not be installed: ' 'winloom kurulamadı: ') + $_.Exception.Message) -ForegroundColor Red
    } finally {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}
