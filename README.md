# PoE2 Asistan

Path of Exile 2 için Windows yardımcı programı. Plan: [PoE2-Asistan-Plan.md](PoE2-Asistan-Plan.md)

**İndir:** Son sürümün kurulum dosyası [Releases](https://github.com/neo545454/poe2-asistan/releases/latest) sayfasında (`..._x64-setup.exe`). 0.2.0 veya daha eskisi kuruluysa bunu bir kez elle indirip kur; sonraki sürümler programın içinden güncellenir. Program imzasız olduğu için Windows ilk açılışta uyarı gösterebilir.

**Discord:** Destek olmak ve sohbet için [sunucumuza katıl](https://discord.gg/txkeu2UwWf).

Bu program Grinding Gear Games ile bağlantılı değildir.

## Kullanım

1. Oyunu **Windowed Fullscreen** modunda çalıştır (tam ekranda pencere oyunun üstünde görünmeyebilir).
2. Programı aç. Pencereyi çarpıyla kapatınca arka planda çalışmayı sürdürür, simgesi saatin yanındadır. Ligini Ctrl+D'ye bastığında ekrandan kendisi okur; okuyamazsa son okuduğu ligi, hiç okumadıysa Conquerors of Wraeclast'ı kullanır.
3. Oyunda item'ın üstünde **Ctrl+D**: fiyat. **Ctrl+T**: açıklaması (skill panelindeki gem'lerde ve pasif ağacında da). Dil, pencerenin üstündeki **TR / EN / TR+EN** düğmesinden anında değişir. **Esc**, **×** veya oyuna tıklamak: kapat.
4. Oyunda **F11**: programın arayüzünü açar, tekrar basınca kapatır. Tuşu değiştirmek için üst çubuktaki **Aç / Gizle** düğmesine tıklayıp yeni tuşa bas. Oyun dışındayken masaüstü kısayoluna veya saatin yanındaki simgeye tıkla.
5. Unique'lerde kopyadan kopyaya değişen değerler baştan işaretli gelir. İlan çıkmazsa birinin işaretini kaldır veya min değerini düşür.
6. **Build** sekmesinde PoB2'de kayıtlı build'ini bir kez seç: oyunda bir şey değiştirince PoB2'de karakterini yeniden içe aktarıp **Ctrl+S**'ye basman yeter, program kendisi günceller. İstersen PoB2 kodunu (veya pobb.in, poe.ninja, maxroll.gg, poe2db.tw, pob.codes bağlantısını) da yapıştırabilirsin; o zaman oyunda item değiştirince kodu yenile. Karakter yüklüyken Ctrl+D penceresi item'ın karakterinin DPS'ine, dayanıklılığına ve dirençlerine etkisini de gösterir. Aynı sekmedeki **En çok ne kazandırır?** hangi pasifin, support'un ve item özelliğinin karakterini en çok güçlendireceğini sıralar.
   0.4.0'da eklenenler:
   - **Karakterimi güncelle:** PoB2'yi açar, orada ne yapacağını yazar ve kaydını bekler. PoB2 kurulu değilse **PoB2'yi indir** düğmesi son sürümün kurulum dosyasını indirir. Kaydedince karakterin programda kendiliğinden güncellenir.
   - **Ctrl+T:** Omen, para birimi, essence, alloy, rün ve anahtar gibi item'ların, waystone ve tabletlerin açıklamaları da Türkçe. Atlas'ta bir harita simgesinin (Mirage of Riches gibi) kartı açıkken de çalışır.
   - **Oyun Türkçeyken (0.4.6):** Item'larda Ctrl+D ve Ctrl+T, oyunun dili Türkçe olsa da çalışır. 0.4.7 ile ödül fiyatları, Expedition rünleri, lig adı ve pasif kartlarında Ctrl+T de Türkçe oyunda okunur; gerçek Türkçe oyunda henüz denenmedi. Skills panelindeki gem kartları ve Alt ile açılan terim kutuları için oyunun dili İngilizce olmalı.
   - **Ctrl+T, denemeler ve terimler (0.4.4):** Trial of the Sekhemas oda kartları, Boon ve Affliction'lar, Trial of Chaos özellikleri ve relic'ler Türkçe. Kart açıkken **Alt**'a basılı tutup Ctrl+T'ye basarsan oyunun açtığı terim kutuları (Honour, Bleeding gibi) da kartın altında Türkçe yazar.
   - **Hesaplanan yetenekler:** Birlikte kullandığın yetenekleri işaretle. Öneriler ve Ctrl+D karşılaştırması hepsine birlikte bakar, her birinin kazancını ayrı yazar.
   - **Pasif ağacı:** Öneriler ağacın üstünde numarayla görünür; tıklayınca seçilir. Başka bir pasife tıklarsan oraya giden yol ve kazancı hesaplanır.
   - **Birlikte hesapla:** Önerilerin solundaki kutucukları işaretleyince hepsinin birlikte ne kazandıracağını gösterir. **Bu build'le devam et** sonraki önerileri ve Ctrl+D karşılaştırmasını o build'e göre yapar, **Kendi build'ime dön** geri alır. Hepsi programın içinde olur; PoB2 kodunu kopyalamak isteğe bağlıdır.
   - **Pazarda ara →:** Önerilen item özelliğini o yuvanın item türünde ve senin seviyende hemen arar. Takılı item'ının özellikleri işaretsiz listelenir; kaybetmek istemediklerini işaretleyip yeniden ara.
   - **Maliyeti hesapla:** Birlikte hesaplanan item'ların yaklaşık fiyatını ve toplamını gösterir. Bütçe yazarsan, aşınca en az kayıpla neyi sonraya bırakacağını söyler. İstek sınırı yüzünden birkaç dakika sürebilir.
7. Ctrl+D penceresinde satırın sonundaki **×** özelliği aramadan çıkarır. **+ Özellik ekle** kutusuna yazarak (Türkçe veya İngilizce) istediğin özelliği ekleyebilirsin. "İşaretliler: en az N tanesi olsun" benzer item'ları da bulur. **Gereken Seviye** satırını işaretleyip sınırını seçebilirsin (0.4.14). İlan türü ve değerlerin yüzde kaç düşürüleceği de bu pencereden seçilir.
8. **Patch Notları** sekmesi son sürümlerde güçlendirilen ve zayıflatılanları tarihiyle ve Türkçe gösterir. Yeni bir yamanın bazı satırları, program güncellenene kadar İngilizce görünebilir. Yeni sürüm gelince sekmede sarı nokta çıkar.
9. Yeni sürüm çıkınca program açılışta haber verir; **Şimdi güncelle** düğmesi indirip kurar ve programı yeniden başlatır.
10. Kalguuran Expedition etkinliğinde **Runeshape Combinations** paneli açılınca ödüllerin fiyatları (poe.ninja) kendiliğinden yanına yazılır, tuşa basmak gerekmez. En değerli ödül sarıdır (hepsinin fiyatı biliniyorsa). "Skill Level 20: …" ödülleri trade sitesinde kendiliğinden, birer birer aranır; bu yüzden birkaç saniye "aranıyor…" yazabilir ve gösterilen değer ilanlarda istenen fiyattır; **~** az satıldığı için fiyatın kesin olmadığını gösterir. Ayarlar'dan kapatılabilir.
11. **Ödül önerisi:** Aynı panelde seçmen gereken ödülün yanında yeşil "★ Bunu seç" yazar. Öneri, sarı çerçeveli yuvadaki rünün [tier listesindeki](https://poe2mt.com/app/expedition/runes) yerine göredir: önce Opulent, sonra Power, Death ve Bond, sonra Time, Oath ve Rebirth. Power öteki rünleri ikiye katlar, aynı rünün ikincisi sayılmaz; çok pahalı bir ödül yine öne geçer.
    - **Değerli unique'ler (0.4.7):** Yerde, envanterde veya Tribute penceresinde görünen değerli unique'in yanına fiyatı (poe.ninja) yazılır; giydiklerin işaretlenmez. En düşük değer Ayarlar'dan değişir, istersen kapatılır.
    - **Para birimi fiyatları (0.4.14):** Envanterde ve stash'te duran para birimi, rün, essence, omen gibi item'ların karesinin sağ altında tanesinin fiyatı (poe.ninja) yazar. Seviyesi resminden anlaşılmayan kesilmemiş gem'lerde yazmaz. Ayarlar'dan kapatılabilir.
    - **Item filtresi (0.4.15):** Ayarlar'da **NeverSink** seçip **Kur** deyince bütün çeşitleri oyun klasörüne iner, hangisini kullanacağını oyunun ayarlarından seçersin. **Fubgun** seçilince filtrelerinin listelendiği sayfa açılır, oradan **Follow** dersin.
    - **Düşme sesleri (0.4.15):** Ayarlar'da item'ı işaretleyip yere düşünce çalacak sesi seç. Önce **Ses dosyası yükle** ile kendi sesini (wav, mp3, ogg) ekle. Duyulması için oyunda filtreyi yeniden yükle. Follow ile alınan filtrelerde çalışmaz.
12. Oyundaki pencere büyük veya küçük gelirse Ayarlar'dan boyutunu değiştir.
13. Arama sonucunda satıcı adına tıklayınca o satıcının aramana uyan ilanları trade sitesinde açılır.

Program açılınca arayüzü de açılır. Pencerenin çarpısı programı kapatmaz, saatin yanındaki simgeye küçültür; Ctrl+D ve Ctrl+T çalışmaya devam eder. Pencereyi simgeye tıklayarak veya oyunda F11 ile açarsın. Tamamen kapatmak için simgeye sağ tıklayıp **Çıkış**'ı seç.
Oyun yönetici olarak çalışıyorsa programı da yönetici olarak aç.

## Geliştirme

Gerekenler: Node 24, Rust (stable, MSVC), Visual Studio C++ araçları.

| Komut | İş |
|---|---|
| `npm install` | Bağımlılıkları kurar |
| `npx tauri dev` | Geliştirme sürümünü açar |
| `npm test` | Ayrıştırma, sorgu ve çeviri testleri |
| `cargo test --lib` (`src-tauri` içinde) | İstek limiti, yerleşim, ayar, ekran okuma ve hesap motoru testleri |
| `cargo test --release pob2_results -- --ignored --nocapture` | `POB_CODES` klasöründeki PoB2 XML'lerinde kayıtlı değerleri motorun sonuçlarıyla karşılaştırır (kodlar paketteki PoB2 sürümüyle kaydedilmiş olmalı) |
| `cargo test --release real_character -- --ignored --nocapture` | `POB_CHARACTER` ile verilen kayıtlı karakterde (`character.json`) önerileri tek tek ve birlikte uygular, sonuçları karşılaştırır |
| `npx tauri build` | Kurulum dosyası: `src-tauri/target/release/bundle/nsis/` |

**Yeni sürüm:** `package.json` içindeki sürümü artır, commit'le, `node tools/release.mjs` çalıştır (`gh` ile neo545454 hesabına giriş gerekir; `DRY_RUN=1` yüklemeden derler). İmza anahtarı `~/.tauri/poe2-asistan.key` dosyasıdır ve repoya konmaz.

**Oyuna yama gelince:** [Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2)'yi indirip
`node tools/build-data.mjs <klasör>` çalıştır, testleri tekrar et. Bu komut gem ve unique çevirilerini yenilemez; yeni gelen satırlar çevrilene kadar İngilizce görünür.

Türkçe oyunun metinleri değiştiyse `tools/build-client-tr.mjs` de çalıştırılır; nasıl yapılacağı dosyanın başında yazıyor.

**PoB2 yeni sürüm çıkarınca:** PoB2'yi `git clone --depth 1 --branch <sürüm>` ile indirip `node tools/pob.mjs <klasör> <sürüm>` çalıştır, `src/i18n.ts` içindeki `buildCredit` sürümünü değiştir, testleri tekrar et. Komut pasif listesini de (`public/data/passives.json`) yeniler; test, Türkçesi olmayan yeni satırları listeler, onlar `passive-lines-tr.json` dosyasına eklenir. Bizim kodumuz yalnızca `engine.lua` içindedir; PoB2 dosyaları değiştirilmez.

**LuaJIT derlenmezse** (`'minilua' is not recognized`): `NoDefaultCurrentDirectoryInExePath` ortam değişkenini kaldır.

## Yapı

- `src/core/`: item ayrıştırma (`parser.ts`), arama sorgusu (`query.ts`), Türkçe oyundan kopyalanan item'ı İngilizceye çevirme (`client-tr.ts`), Türkçe (`turkish.ts` kurallar, `terms.ts` sözlük, `item-text.ts` omen ve para birimi gibi item'ların açıklama kalıpları), açıklama kartı (`card.ts`; ekrandan okunan gem `screen.ts`, pasif, Atlas simgesi ve deneme özelliği `passive.ts`, Alt ile açılan terim kutuları `keywords.ts`), aramaya özellik ekleme (`stat-search.ts`), patch notları (`patch.ts`; Türkçesi `patch-tr.ts` ve `public/data/patch-tr.json`), vurgulama (`highlight.ts`), önerilen özelliğin araması (`wanted.ts`), maliyet ve bütçe hesabı (`cost.ts`)
- `public/data/`: item ve istatistik verisi (`items.json`, `stats.json`), gem açıklamaları (`gems-tr.json`), gem istatistik satırları (`gem-lines-tr.json`), unique özellikleri (`unique-lines-tr.json`), gem adları ve kademeleri (`gem-names.json`), pasifler (`passives.json`) ve Türkçeleri (`passive-lines-tr.json`), Atlas simgeleri ile harita, waystone ve tablet cümleleri (`map-tr.json`), Atlas ağacı (`atlas-tr.json`), denemeler (`trials-tr.json`), terimler (`terms-tr.json`), Türkçe oyunun kendi metinleri (`client-tr.json`)
- `src/ui/`: pazar, Türkçe, build, patch notları ve ayar ekranları; item karşılaştırma (`compare.ts`), güçlendirme önerileri ve birlikte uygulama (`improve.ts`), maliyet (`cost.ts`), ödül fiyatları (`rewards.ts`). PoB2 değerlerinin adları ve biçimi: `src/core/stats.ts`
- `src-tauri/engine/`: PoB2'nin hesap dosyaları (`pob.zip`) ve köprü (`engine.lua`)
- `src-tauri/src/`: kısayollar ve pencere (`lib.rs`), oyundan kopyalama ve yerleşim (`game.rs`), para birimi fiyatları (`coins.rs`), item filtresi ve düşme sesleri (`filter.rs`), ekrandan lig, kart ve kart yeri okuma (`league.rs`), ödül panelini bulma ve fiyatlama, para birimi kurları (`rewards.rs`), trade istemcisi (`trade.rs`), istek limiti (`limiter.rs`), PoB2 motor süreci (`engine.rs`), kayıtlı karakter (`build.rs`), PoB2'nin kayıtlı build'leri (`pob.rs`), patch notlarını indirme (`patches.rs`), Expedition rünleri ve ödül önerisi (`runes.rs` ve `rune-recipes.json`)
