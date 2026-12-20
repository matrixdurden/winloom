# Modül yazmak

Bir modül üç parçadır ve başka hiçbir yere dokunmaz:

| Parça | Yer |
| --- | --- |
| Arka uç | `crates/modules/<id>/` (Rust crate'i) |
| Sayfa | `ui/src/modules/<id>/index.ts` + `Page.svelte` |
| Sahte arka uç (tarayıcıda deneme) | `ui/src/mock/<id>.ts` |

Uygulamaya iki satırla bağlanır: `app/Cargo.toml`'da bağımlılık, `app/src/registry.rs`'de `&<id>::MODULE`.
Arayüz kendi klasörünü kendisi bulur (`import.meta.glob`).

## Arka uç

```rust
pub static MODULE: Def = Def { id: "ornek", create, uninstall, cli, ..Def::BASE };

fn create(ctx: Ctx) -> Result<Arc<dyn Module>, String> { … }
```

Sözleşmenin tamamı `crates/core/src/module.rs`'de; örnek modül `crates/modules/tunnel`.

- `state()` sayfanın gördüğü bütün durumdur (JSON). Bir şey değişince `ctx.push(self.state())`.
  Sık değişen bilgi (ölçer, hız) yalnızca `ctx.host.visible()` iken gönderilir.
- `call(method, args)` sayfadan, kısayoldan, tepsiden ve öbür modüllerden gelir; bekleyebilir. Hata yazısı kullanıcıya
  aynen gösterilir: ne oldu ve ne yapmalı, `t!("English", "Türkçe")` ile iki dilde.
- `actions()` tek dokunuşluk işlerdir: komut paletinde, tepside (`tray: true`) ve Ayarlar › Kısayollar'da kendiliğinden çıkar.
  Sayfada göstermek için `$kit`'teki `Shortcut`; ilk açılışta kendiliğinden atanacaklar `Def::keys`.
  Liste değişince (yeni düzen, yeni ses) `ctx.host.actions_changed()`; adı kullanıcıdan gelen iş için `Text::named(en, tr)`.
- `summary()` ana sayfadaki kutucuktur: kısa bir değer, bir satır ayrıntı.
- `stop()` iş parçacıklarını durdurur **ve sistemde değiştirdiğini geri alır** (gizlenen görev çubuğu, değişen parlaklık…).
- `uninstall()` modülün bıraktığı her şeyi siler (görev, sürücü, kayıt defteri).
- `cli()` yönetici izni isteyen işler içindir: `win::elevate_self(&["ornek", "kur"])` winloom.exe'yi izinle yeniden
  çalıştırır, komut penceresiz işler.
- Ayar ve veri `ctx.store::<T>("ad")` ile `%APPDATA%\winloom\<id>\ad.json`'da durur; `#[serde(default)]` zorunlu.
- Ek pencere (`ctx.host.open_window`) yalnızca işin kendisi bir pencereyse açılır: dock çubuğu, duvar kâğıdı, seçim
  ekranı. Ayarlar hep sayfadadır. Görünümü `ui/src/windows/<view>.svelte`.
- Çekirdekte hazır olanlar: `Store`, `Stopper`, `hotkey`, `http`, `win`, `time`, `osd` (kısayolun sonucunu ekranda gösterir), `log!`, `t!`.

## Sayfa

Parçalar `$kit`'ten: `Page`, `Section`, `Row`, `Toggle`, `Seg`, `Select`, `Slider`, `Field`, `KeyInput`, `Shortcut`, `Color`, `Button`,
`Note`, `Empty`, `Dialog`, `Spark`. Bütün sayfalar aynı düzendedir: başlık + bir kart + satırlar.

- Sayfa başlığında yalnızca simge ve ad. Alt ekranlar sekmedir (`Page tabs`).
- Bir satır, bir ayar. İkinci satır (`sub`) yalnızca başlık yetmiyorsa.
- Renkler yalnızca CSS değişkenleriyle (`--text --muted --faint --card --raised --line --accent --on-accent --good --warn
  --bad --solid --hover`, `--r --r-s --fast`): her temada, açıkta ve koyuda doğru görünmeli.
- Yazılar `t('English', 'Türkçe')`; düğme ne yapacağını söyler ("Kaydet", "Dene").
- `run(id, method, args)` hatayı kendisi bildirir; `call` fırlatır. Olay: `on(id, event, f)`.
- Yalnızca simgeden oluşan düğmeye `label` verilir; her şey klavyeyle kullanılabilir.

## Denemek

```bash
make ui        # tarayıcıda, sahte arka uçla: http://localhost:1430/?page=<id>
make test      # cargo test + svelte-check
make build     # target/…/release/winloom.exe
```

`WINLOOM_DATA=<klasör>` verilen winloom.exe ayarlarını orada tutar ve kurulu kopyayla yan yana çalışır.
