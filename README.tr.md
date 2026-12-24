<p align="center"><img src="app/icons/128.png" width="96" alt=""></p>
<h1 align="center">winloom</h1>
<p align="center">Windows araçların tek uygulamada. İstediğini aç; kapattığın iz bırakmaz.</p>
<p align="center">
  <a href="https://github.com/matrixdurden/winloom/releases/latest"><img src="https://img.shields.io/github/v/release/matrixdurden/winloom?label=s%C3%BCr%C3%BCm&color=e2654a" alt="Son sürüm"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2b2b2b" alt="Windows 10 ve 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-2b2b2b" alt="MIT lisansı"></a>
  · <a href="README.md">English</a>
</p>

<p align="center"><img src="docs/img/home.png" width="860" alt="winloom'un ana sayfası: VPN durumu ve haftalık düzen; ses, pil, tıklayıcı ve dock kartları"></p>

## Kurulum

PowerShell'i aç ve yapıştır:

```powershell
irm https://github.com/matrixdurden/winloom/raw/main/install.ps1 | iex
```

Son sürümü indirir, SHA-256 özetini doğrular ve `%LOCALAPPDATA%\Programs\winloom`'a kurar. Yönetici izni ve kurulum
sihirbazı yok. Aynı satırı yeniden çalıştırmak onarır ya da günceller.

**Kendini günceller.** winloom birkaç saatte bir GitHub'daki yayınlara bakar, yeni sürümü arka planda indirir,
doğrular ve bir sonraki açılışta kurar; *Ayarlar › Güncellemeler*'den hemen de kurulabilir. Sen çalışırken hiçbir şey
değişmez; olmayan bir güncelleme eski dosyaları geri koyar.

## Neden

Windows'ta her küçük ihtiyaç kendi programını, tepsi simgesini ve kalıntısını getirir. winloom'da her araç bir
**modüldür**. İstediklerini açarsın; gerisi ne çalışır ne görünür. Kapattığın modül değiştirdiğini geri koyar: görev
çubuğunu, duvar kâğıdını, güç ayarlarını.

## Modüller

### VPN ve sansürü aşmak

<img src="docs/img/vpn.png" width="430" align="right" alt="VPN sayfası">

[tunnel](https://github.com/matrixdurden/tunnel)'ı yönetir: **VPN**, **DPI** (kendi bağlantından, filtreye
takılmadan) ya da **kapalı**.

- **Haftalık düzen**: her güne bir mod ver, günleri saatlere böl, özel tarihler ekle.
- "Okulun Wi-Fi'ında VPN", "bu oyun açıkken DPI" gibi **kurallar**.
- Elle seçtiğin mod, düzenin bir sonraki değişimine ya da seçtiğin süreye kadar kalır.
- Sunucu cevap vermezse DPI'a döner.
- Anlık hız, güne ve uygulamaya göre kullanılan veri, ağ testi.
- Mod sen yokken de değişebilsin diye Windows **bir kez** yönetici izni ister.

<br clear="right">

### Ses

<img src="docs/img/sound.png" width="430" align="right" alt="Ses sayfası">

- Çıkışı ya da mikrofonu tek tuşla değiştir; bütün mikrofonları birden sustur.
- **Uygulama başına** ses düzeyi ve çıkış aygıtı.
- "Kulaklık + kulaklık mikrofonu", "hoparlör + kamera mikrofonu" gibi kayıtlı düzenler.
- Kulaklık çıkınca müziği duraklatır.

<br clear="right">

### Ses paneli

<img src="docs/img/soundboard.png" width="430" align="right" alt="Ses paneli sayfası">

- Sesleri sanal mikrofon sürücüsü kurmadan **doğrudan mikrofonuna** çalar.
- Her sese bir kısayol, klasörler, süzgeç.
- Duyduğun son 10 saniyeyi yeni bir ses olarak kaydeder.
- Eklenecek yeni sesler bulur.

<br clear="right">

### Ekran görüntüsü

<img src="docs/img/screenshot.png" width="430" align="right" alt="Ekran görüntüsü sayfası">

- Ekranı dondurur: bir alan sürükle ya da bir pencereye tıkla.
- Üstüne çiz: kalem, fosforlu kalem, çizgi, ok, kutu, daire, yazı, numaralı adımlar ve bulanıklık.
- Kopyala, kaydet ya da her şeyin üstüne **iğnele**.
- Aynı alan yeniden, bütün ekran, gecikme, imleç.

<br clear="right">

### Dock

<img src="docs/img/dock.png" width="430" align="right" alt="Dock sayfası">

- Görev çubuğunun yerine bir dock; tek ekranda ya da her ekranda.
- Sabitlenmiş ve açık uygulamalar, rozetler, yığın olarak açılan klasörler.
- Ağ, ses, pil, saat ve gizli simgeler.
- Boyut, kenar, büyüteç; yerini tutsun mu, kenara mı çekilsin, gizlensin mi. Dock kapanınca görev çubuğu geri gelir,
  winloom çökse bile.

<br clear="right">

### Pil

<img src="docs/img/battery.png" width="430" align="right" alt="Pil sayfası">

- Üç vites: **prizde**, **dışarıda** ve **hayatta kalma**; takıp çıkardıkça kendiliğinden seçilir.
- Bir şarjın ne kadar gittiğini senin kullanımından öğrenir.
- Uygulama kuralları: oyuna tam güç, tarayıcıya tasarruflu ekran kartı.
- Azalınca uyarır; pil sağlığı için ne zaman fişten çekeceğini söyler.

<br clear="right">

### Işıklar

<img src="docs/img/lights.png" width="430" align="right" alt="Işıklar sayfası">

- Bluetooth ışıkların için renk, parlaklık, efekt ve sahneler.
- Ekranı ya da müziği izler, saate göre değişir.

<br clear="right">

### Tıklayıcı

<img src="docs/img/clicker.png" width="430" align="right" alt="Tıklayıcı sayfası">

- Bir tuşa bastıkça ya da yeniden basana dek tıklamayı, tekerleği, bir tuşu ya da kaydı yineler.
- Hız ve sınırlar; yalnızca bir uygulamada çalışan tetikler.

<br clear="right">

### Duvar kâğıdı

<img src="docs/img/wallpaper.png" width="430" align="right" alt="Shader stüdyosu">

- Simgelerinin arkasında video, resim, slayt ve shader; her ekrana ayrı.
- **Shadertoy gibi bir shader stüdyosu**: Common, Buffer A–D, Cube A, Image ve Sound geçişleri, her birine dört kanal.
- Kanala resmin, videon, müziğin, 360° fotoğrafın, çalan ses, mikrofon, kamera, klavye ya da hazır dokular, gökler ve
  3B gürültü konur.
- Başlamak için örnekler: 3B sahne, resminin 3B hâli, gökteki ayna, bulut, su, müzik, ses.
- Gündüze bir, geceye bir; ya da haftanın her gününe bir.
- Masaüstünde saatler ve küçük araçlar.
- Bir pencere masaüstünü kaplayınca ya da pildeyken dinlenir.

<br clear="right">

## Senin olsun

<img src="docs/img/themes.png" width="430" align="right" alt="Görünüm sayfası">

- Başlangıç için sekiz tema; koyu ve açık.
- Vurgu, zemin, derinlik, karşıtlık, yoğunluk, köşeler, yazı tipi, saydamlık ve dokuma deseni ayrı ayrı ayarlanır.
- Temalar dosya olarak paylaşılır.
- Her modülün işine genel kısayol; Ctrl K bütün sayfalarda ve ayarlarda arar.
- Türkçe ve İngilizce.

<br clear="right">

## Kaldırmak

*Ayarlar › Kaldır* ya da Windows'un uygulama listesi. Ayarlar, zamanlanmış görevler ve kayıt defteri girdileri de
gider. `tunnel` programı kalır; onu `tunnel remove` kaldırır.

## Derlemek

WSL içinde Windows için derlenir (Rust 1.90+, `x86_64-pc-windows-gnu` için MinGW, Node 22+); Tauri 2, Rust ve
Svelte 5.

```bash
make ui        # arayüz tarayıcıda, sahte arka uçla
make test      # denetimler ve testler
make install   # derler ve %LOCALAPPDATA%\Programs\winloom'a kurar
make release   # v<sürüm>'ü GitHub'da yayınlar; notları docs/notes/<sürüm>.md
```

Yeni modül yazmak: [docs/MODUL.md](docs/MODUL.md). Her sürümde ne değişti:
[yayınlar](https://github.com/matrixdurden/winloom/releases).

[MIT](LICENSE)
