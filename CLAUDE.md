# winloom

Windows araçları tek uygulamada. Tauri 2 + Rust + Svelte 5; WSL içinde Windows'a çapraz derlenir.

- Yeni modül: `docs/MODUL.md`. Modüller birbirini tanımaz; ortak olan `crates/core`'a gider.
- `make ui` (tarayıcı, sahte arka uç), `make test`, `make build`, `make install`.
- Yapay zekâ özelliği yok ve eklenmez.
- Yorumlar ve commit iletileri Türkçe; kullanıcının gördüğü her yazı iki dilde (`t!` / `t()`).
- Tek pencere. Sayfa başlığında yalnızca simge ve ad; alt ekranlar sekme; her sayfa `$kit` parçalarıyla kurulur.
- `svelte-check` 0 hata, 0 uyarı verir.

## tunnel

VPN sayfası kurulu `tunnel.exe`'yi (github.com/matrixdurden/tunnel) yönetir; onun kodunu içermez.

- Bağlantıdaki (`tunnel:…`) anahtar hiçbir yere yazılmaz: günlük, hata iletisi, ekran görüntüsü.
- Bu bilgisayarda `dpi` sürekli açıktır; deneme için kapatılırsa yeniden açılır.
- Kendiliğinden mod değişimi bir kerelik yönetici izniyle kurulan `\winloom` zamanlanmış görevleriyle yapılır
  (`crates/modules/tunnel/src/tasks.rs`).

## Deneme

`WINLOOM_DATA=<klasör>` ayarları ayırır ve kurulu kopyanın yanında çalışır.
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` ile gerçek pencere CDP'den sürülür.
