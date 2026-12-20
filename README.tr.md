<p align="center"><img src="app/icons/128.png" width="96" alt=""></p>
<h1 align="center">winloom</h1>
<p align="center">Windows araçların tek uygulamada. <a href="README.md">English</a></p>

Her küçük ihtiyaç için ayrı program, ayrı tepsi simgesi, ayrı kalıntı gerekmesin. winloom'da her araç bir
**modüldür**: istediğini açarsın, gerisi çalışmaz ve karşına çıkmaz. Kapattığın modül, sistemde değiştirdiğini geri alır.

## Modüller

| | |
| --- | --- |
| **VPN** | [tunnel](https://github.com/matrixdurden/tunnel)'ı yönetir: VPN, DPI ya da kapalı. Haftalık düzen, özel tarihler, ağa ve uygulamaya göre kurallar |
| **Ekran görüntüsü** | Ekranı dondurur; alan ya da pencere seç, üstüne çiz, kopyala, kaydet, ekrana iğnele |
| **Dock** | Görev çubuğunun yerine geçen dock ve üst çubuk |
| **Duvar kâğıdı** | Video, resim ve slayt; ekran başına ayrı |
| **Ses** | Aygıtlar arası tek tuşla geçiş, uygulama başına ses ve çıkış, kayıtlı düzenler |
| **Ses paneli** | Sesleri sanal mikrofon kurmadan doğrudan mikrofona çalar |
| **Işıklar** | Işığı ekrana, müziğe ya da saate uydurur |
| **Pil** | Üç vites: prizde, dışarıda, hayatta kalma. Kalan süreyi senin kullanımından öğrenir |
| **Tıklayıcı** | Tuşa bastıkça tıklamayı, tekerleği, tuşu ya da kaydettiğin hareketi yineler |

## VPN'in haftalık düzeni

Her güne bir mod verilir: VPN, DPI, kapalı ya da serbest. Günün içine saat aralığı, takvime özel tarih eklenir;
"okulun Wi-Fi'ına bağlıyken VPN", "şu oyun açıkken DPI" gibi kurallar da yazılabilir. Elle mod seçersen düzen
bir sonraki değişime (ya da senin seçtiğin süreye) kadar bekler. Sunucu cevap vermezse DPI'a dönebilir.

Modun sen yokken de değişebilmesi için Windows **bir kez** yönetici izni sorar.

## Görünüm

Sekiz hazır tema var; zemin, vurgu, yoğunluk, köşe, yazı tipi, saydamlık ve dokuma deseni ayrı ayrı ayarlanır.
Tema dosya olarak paylaşılabilir.

## Derlemek

WSL içinde Windows için derlenir (`x86_64-pc-windows-gnu`, MinGW, Node 22+, Rust 1.90+).

```bash
make test      # denetimler
make build     # winloom.exe + WebView2Loader.dll
make install   # %LOCALAPPDATA%\Programs\winloom; yönetici izni istemez
```

Yeni modül yazmak: [docs/MODUL.md](docs/MODUL.md).

## Kaldırmak

Ayarlar › Kaldır ya da Windows'un uygulama listesi. Ayarlar, görevler ve kayıt defteri girdileri de gider; `tunnel` kalır.

[MIT](LICENSE)
