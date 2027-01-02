# PoE2 Asistan: Proje Planı

**Tarih:** 22 Aralık 2026 (güncelleme: 26 Aralık 2026)
**Durum:** 1. aşama (0.1.0) ve 2. aşama (0.2.0) bitti. 3. aşama sürüyor. Son yayımlanan sürüm: 0.4.15 (2 Ocak 2027). Ayrıntı: [Nerede kaldık](#nerede-kaldık)
**Ad:** "PoE2 Asistan" geçici isim.

## Nerede kaldık

**Sırada**
0. 0.4.15 yayımlandı (2 Ocak 2027): filtre kurma, düşme sesleri, hızlanan para birimi fiyatları, relic özellikleri (ayrıntı dosyanın sonunda). 0.4.14 (2 Ocak 2027): para birimi, rün, essence gibi item'ların karesinde fiyat, Ctrl+D'de Gereken Seviye (ayrıntı dosyanın sonunda). Oyunda denenmeden yayımlandı. 0.4.13 (1 Ocak 2027): Expedition sekmesi, waystone ve tablet rehberi, F5/F6 taş sıralaması kaldırıldı; ödül önerisi rün tier listesine göre; Ctrl+D ve görünmez karakter düzeltmeleri (ayrıntı dosyanın sonunda). Oyunda denenmeden yayımlandı. 0.4.12 (31 Aralık 2026): Ctrl+T farenin altındaki her yazıyı çeviriyor, Ctrl+D'de yüzde ayarı var, bilinen fiyatlar poe.ninja'dan geliyor, trade aramaları hafifletiliyor (ayrıntı dosyanın sonunda). 0.4.11 (30 Aralık 2026): değerli unique'lerin çevresine çerçeve çizilmiyor, yalnız fiyat yazılıyor; envanter kapanınca yazı hemen kalkıyor. 0.4.10 (29 Aralık 2026): Build sekmesinde karakter adı düğmeyle üst üste binmiyor (unique işaretinin `.unique` stili karışıyordu, `.unique-mark` oldu), Birleşik DPS minyonların hasarını da sayıyor. Ödül önerisi ("★ Bunu seç") F5'e basmadan da çıkıyor. Ekran kartı çökünce saydam pencereler siyah kutu olarak kalıyordu; program çizim sürecinin öldüğünü görünce onları gizleyip kendini sessizce yeniden başlatıyor (`watch_drawing`). 0.4.9 (27 Aralık 2026): Expedition'da yalnızca paneli açılan taşlar F6 (Bitir) ile sıralanıyor; uzaklık, yarıçap ve detonatör kaldırıldı. Oyunda denenmeden yayımlandı. Aynı gün 0.4.8: taş sırası ancak bütün taşların rünleri okununca çıkıyor, Power rünü iki kez sayılmıyor. Oyunda denenmeden yayımlandı. Aynı gün 0.4.7: Expedition'da rota yerine taşların sırası, F5 ile harita okuma, ödül önerisi, waystone ve tablet rehberi, değerli unique işaretleri (giyilenler hariç), Türkçe oyunda ekrandan okunan yerler. Son hâli oyunda denenmeden yayımlandı; bakılacaklar dosyanın sonunda: [Waystone, tablet, rün birikmesi ve unique'ler](#waystone-tablet-rün-birikmesi-ve-uniqueler-27-aralık-2026-047)
1. 0.4.6 yayımlandı (27 Aralık 2026): oyun Türkçeyken Ctrl+D ve item'larda Ctrl+T, panonun kopyalamadan önce boşaltılması, "Yeniden hesapla" düğmesinde bölüm ve süre. Proje sahibi bunları oyunda denemeden yayımlattı; ilk bakılacak şey Türkçe oyunda Ctrl+D (rare, unique, büyülü item, gem). Bir önceki sürüm 0.4.5 (26 Aralık 2026): rünü çok olan taş rotanın sonuna kalıyor, yan yana taşların panelleri karışmıyor, Ctrl+D önceki item'da takılı kalmıyor (proje sahibi düzeldiğini gördü; kesin sebep bulunamadı, tekrar ederse pencerede hata yazısı çıkar). Program içinden güncelleme 0.3.0'dan 0.4.0'a geçişte çalıştı; pencerenin güncellemeden sonra kendiliğinden açılması 0.4.4'e geçişte görülecek. Eski adresi arayan 0.1.0 ve 0.2.0 kendiliğinden güncellenemez, yeni sürüm bir kez elle kurulur.
2. 0.4.15'in oyunda denenmesi (proje sahibi): önerileri birlikte uygulama, "Pazarda ara", maliyet hesabı (sürerken Ctrl+D beklemeden çalışıyor mu, Lineage support fiyatı geliyor mu), Türkçe patch notları, üst çubuktaki tuş atama, "Karakterimi güncelle" (PoB2 açılıyor mu, kayıttan sonra karakter yenileniyor mu), pasif ağacından seçim, omen, waystone, tablet ve Atlas simgelerinde Ctrl+T. Kurulu program açıkken deneme sürümü açılmaz; önce o kapatılır
3. Expedition taş sırasının ve yeni Ctrl+T çevirilerinin oyunda denenmesi (proje sahibi; bakılacaklar bu dosyanın sonunda)
4. 3. aşamanın kalanı: internetteki güncel build'leri toplayıp geliştirme (önce otomatik okumaya izin veren kaynaklar belirlenecek), en iyi 3 build'in karşılaştırılması, item'larda "şart / iyi olur / fark etmez" tablosu

**3. aşama** (sürüyor)
- [x] "En çok ne kazandırır?": yeni puanın yeri, pasif değişimi, support değişimi ve item özellikleri. Hedef: dengeli, hasar, dayanıklılık. Her öneri motorda baştan hesaplanır; direnci, niteliği, ruhu veya manası yetmeyen pasif ve support değişiklikleri elenir.
- [x] Önerileri birlikte uygulama (25 Aralık 2026, 0.4.0): kutucukla seçilenler PoB2'nin kendi işlevleriyle uygulanır, çıkan build baştan yüklenip hesaplanır. "Bu build'le devam et" programda o build'e geçer, "Kendi build'ime dön" geri alır. PoB2 kodu isteğe bağlıdır; PoB2 kurmak gerekmez.
- [x] Item önerisinde "Pazarda ara" (25 Aralık 2026, 0.4.0): o yuvanın item türünde yalnızca önerilen özelliği ve karakterin seviyesine uyan item'ları hemen arar. Takılı item'ın özellikleri işaretsiz listelenir, istenen eklenip yeniden aranır. PoB2'deki 1689 item özelliği satırının 1687'si sitede aranabiliyor.
- [x] Maliyet hesabı (25 Aralık 2026, 0.4.0): birlikte hesaplanan item'ların ve Lineage support'ların yaklaşık fiyatı ve toplamı. Yeni özelliği taşıyıp takılı item'ın olabildiğince çok özelliğini koruyan ilanlar aranır (en az 3 ilan çıkan en sıkı arama), fiyat en ucuz 10 ilanın ortancasıdır. Kur poe.ninja'dan gelir. Bütçe yazılırsa en az kayıpla neyin bırakılacağı motorda hesaplanır. İstek hakkının yarısı Ctrl+D'ye kalır.
- [x] PoB2 kaydını izleme (25 Aralık 2026, 0.4.0): PoB2'de kayıtlı build bir kez seçilir; dosya değişince karakter birkaç saniyede kendiliğinden güncellenir, seçili yetenek adıyla korunur, önerilerle kurulan build kapanır. Dosya yalnızca okunur. PoB2'deki gibi hesap izniyle doğrudan bağlanmak için GGG'den uygulama kimliği gerekir; GGG 25 Aralık 2026'da yeni başvuru almıyordu. PoB2'nin kimliği veya girişi kullanılmaz.
- [x] "Karakterimi güncelle" düğmesi (25 Aralık 2026, 0.4.0): PoB2'yi açar veya açıksa öne getirir, adımları yazar, yeni kaydı görünce "Karakterin güncellendi" der. İzlenen kayıt yoksa düğmeden sonra PoB2'ye kaydedilen ilk build izlenmeye başlar. PoB2'nin içindeki düğmelere program basmaz. PoB2'nin gerçekten açılması henüz denenmedi.
- [x] Birkaç yeteneği birlikte hesaplama (25 Aralık 2026, 0.4.1): seçilenler PoB2'nin Full DPS hesabına girer. Sıralamanın yarısı toplam DPS'e, yarısı her yeteneğin kendi artışının ortalamasına bakar. Support'ların tetiklediği ek yetenekler toplama katılmaz. Support önerisi her seçili yetenek için ayrı aranır.
- [x] Ödül panelinde "Skill: …" ve "Support: …" satırları da fiyatlanır (25 Aralık 2026, 0.4.1); seviyesi yazmayan skill'in fiyatı yaklaşıktır.
- [x] Pasif ağacı (25 Aralık 2026, 0.4.0): öneriler ağacın üstünde numarayla görünür, tıklayınca seçilir. Öneri olmayan bir pasife tıklanınca yolu ve kazancı motorda hesaplanır. Ascendancy pasifleri çizilmez; yalnızca silah seti puanıyla alınanların üzerinden gidilen pasifler seçilemez.
- Birlikte uygulamada yoldaki nitelik düğümlerine en iyi sonucu veren nitelik seçilir. Aynı yuvayı isteyen support'lardan ilki uygulanır, kalanlar "hesaba katılmadı" diye yazılır. Birkaç yuvaya uyan item özelliği listedeki ilk uygun yuvaya eklenir.
- Düzeltildi: pasif değiştirme önerileri, iki dal birlikte sökülünce kopan başka pasifleri görmüyor ve kazancı fazla gösterebiliyordu (0.3.0'da var).
- Proje sahibinin karakterinde denenen pasif önerileri, PoB2'nin kendi düğüm alma ve sökme işlevleriyle uygulanınca aynı DPS'i verdi. Dayanıklılık önerilene eşit veya biraz daha yüksek çıktı (yoldaki nitelik düğümleri hesaba katılmıyor).
- PoB2'nin katkısını ölçemediği support'lara (ör. ek mermi, süre) dokunulmaz ve bunlar listelenir. Sökülen pasiflerde aynı durum varsa uyarı yazar.
- Ascendancy düğümleri, silah setine özel pasifler ve mücevherler henüz değerlendirilmiyor.

**Oyunda çalıştığı görülenler**
- Ctrl+D ile pazar araması: ilanlar, fiyatlar ve satıcı listesi geliyor
- Skill paneline takılı gem'lerin ekrandan okunması
- Başka item'a geçince tıklamadan tekrar okuma
- Unique özelliklerinin Türkçesi
- Ctrl+D aramasına özellik ekleme (Spirit) ve pencerenin yeni boyutu
- Pasif ağacında Ctrl+T
- Item karşılaştırma: sonuçlar PoB2'yle aynı
- Dil düğmesi (TR, EN, TR+EN)
- Unique'lerde değişken değerlerin baştan işaretli gelmesi

**Yazıldı, oyunda henüz doğrulanmadı**
- Önerileri birlikte uygulama, "Pazarda ara" ve maliyet hesabı. Geliştirme sırasında gerçek motor ve gerçek trade sitesiyle denendi: 5 yuvanın fiyatı bulundu. Bütçe önerisi yalnızca sahte ilanlarla denendi.
- "Karakterimi güncelle": arayüzü gerçek motor ve taklit kayıtla, PoB2'nin kurulu olduğu yerin bulunması proje sahibinin bilgisayarında denendi. PoB2'nin açılması ve öne gelmesi denenmedi.
- Ctrl+T'nin genişletilmesi (26 Aralık 2026, 0.4.3): ekran iki boyda okunur, Atlas ağacı (184 farklı düğüm) ve gem olmayan yetenekler (yükseliş, item; 316 açıklama) eklendi, tanınmayan kartta farenin yakınındaki satırlar çevrilir. Projectile Damage pasifi ve Cadigan's Masterwork, proje sahibinin görüntülerinde tanındı. Alt ile açılan terim açıklamaları ve denemeler 0.4.4 ile eklendi (dosyanın sonuna bak).
- Omen, para birimi, waystone, tablet ve Atlas simgelerinde Ctrl+T. Mirage of Riches kartı, proje sahibinin ekran görüntüsünde programın okuyucusuyla tanındı.
- Kısa açıklamalarda çıkan gereksiz kaydırma çubuğunun gitmesi
- Pencerenin oyunun kartına bitişik açılması
- Verilen yeteneğin (Grants Skill) aramaya katılması
- Patch Notları sekmesi
- Ligin ekrandan okunması: başka bir ligdeyken doğru lige geçiyor mu
- Satıcı bağlantısı ve "Sitede aç" (Firefox'taki uyarının bittiği)
- Kısayolun, program dosyası yenilenince yeni sürümü açması
- Kurulum dosyasıyla başka bir bilgisayara kurulum

**Çevirilerin durumu**
- Gem'ler: 876 açıklama ve oyuncu gem'lerindeki 2385 istatistik kalıbının 2383'ü
- Unique'ler: PoB2 listesindeki 499 unique'in özellikleri. Özel adlar (Avatar of Fire gibi) İngilizce kalır; hikâye metinleri ve parantezli notlar gösterilmez.
- Omen, para birimi, essence, alloy, rün, anahtar ve görev item'ları (25 Aralık 2026, 0.4.0): PoE2 Wiki'deki 1278 açıklama bloğunun fuar hediyesi bir item dışında hepsi. Metinler kalıp olarak çevrilir, satır sonunun yeri fark etmez. Kozmetik item'lar çevrilmedi.
- Atlas ve haritalar (25 Aralık 2026, 0.4.0): poe2db'deki açıklamalı 140 harita simgesi ekrandan okunur; pazar verisindeki 277 harita, waystone ve tablet cümlesinin 274'ü. Breach, Shrine, Strongbox gibi mekanik adları İngilizce kalır. Harita düğümlerinin kendi kartı (ad, boss) çevrilmez.
- Pasif node'lar: ağaçtaki bütün özellikler. Oyun pasifte metin kopyalatmadığı için (proje sahibi denedi) ekrandan okunur.

**1. aşamanın bitmesi için kalan**
1. Yukarıdaki maddelerin oyunda denenmesi (proje sahibi)
2. Birkaç item'da fiyatların trade sitesiyle aynı çıktığının kontrolü (proje sahibi)
3. Belirsiz terimlerin onayı (proje sahibi): Impale = Saplama, Pin = Sabitleme, Daze = Afallatma, Infusion = Aşılama, Remnant = Kalıntı, Glory = Şan, Guard = Muhafaza
4. Otomatik güncellemenin gerçek bir sürüm geçişinde denenmesi
5. Gem ve unique çevirilerini oyun yamasından sonra yenileyen araçların projeye eklenmesi

**Proje sahibinin 24 Aralık 2026 istekleri**
- [x] Program her açılışta yeni patch gelmiş mi bakar; "Patch Notları" sekmesi tarihle birlikte güçlendirilen, zayıflatılan ve yeniden düzenlenenleri eski ve yeni değerleriyle gösterir. Bakılmamış yeni sürüm sekmede noktayla işaretlenir. Kaynak PoE2 Wiki API'sidir; resmi forum otomatik okumaya kapalıdır.
- [x] Ctrl+D aramasında özellik çıkarma (×) ve bütün özellikler içinden Türkçe veya İngilizce arayıp ekleme; "en az N tanesi olsun" seçeneği
- [x] Ctrl+D penceresinde dil değiştirme (TR, EN, TR+EN düğmesi)
- [x] Oyundaki pencere %80 boyutta; Ayarlar'dan değişir
- [x] Ctrl+D penceresinde yalnızca item'ın özellikleri: "Eşleşmedi" kutusu kaldırıldı, aranamayan özellik düz satır olarak durur
- [x] Ana pencerenin çarpısı pencereyi saatin yanındaki simgeye küçültür; program oradaki Çıkış ile kapanır (25 Aralık 2026'da proje sahibinin isteğiyle değişti)
- [x] Program açılınca yeni sürüm varsa "Şimdi güncelle" düğmesi çıkar; indirip kurar ve yeniden başlatır. Oyun öndeyse pencere kendiliğinden açılmaz.
- [x] Patch notlarının tam Türkçesi: 0.5.5 – 1.0.1 arası elle çevrildi (`public/data/patch-tr.json`). Yeni yamalarda yalnızca kalıba uyan satırlar kendiliğinden çevrilir (`src/core/patch-tr.ts`); kalanlar sözlüğe eklenene kadar İngilizce görünür.
- [x] Üst çubukta "Aç / Gizle" tuşu (F11); tıklanıp başka tuş atanabilir
- [x] Kalguuran Expedition ödül panelinde ("Runeshape Combinations") fiyatların tuşsuz, kendiliğinden panelin yanına yazılması (proje sahibi oyunda denedi, çalışıyor)
- [ ] Support gem kullanınca açılan, sahip olunmayan support'ların da listelendiği ekranda Ctrl+T çalışmıyor (düzeltmek için o ekranın görüntüsü bekleniyor)

**Repo:** https://github.com/neo545454/poe2-asistan (herkese açık). Güncellemeler Releases sayfasından gelir. İmza anahtarı yalnızca proje sahibinin bilgisayarındadır (`~/.tauri/poe2-asistan.key`); kaybolursa kurulu programlar yeni sürüm alamaz.

**2. aşama** (tamamlandı, 24 Aralık 2026)
- PoB2 0.28.0 motoru (oyunun 1.0.1 sürümü) programın içinde. Build sekmesine PoB2 kodu veya bağlantısı yapıştırılıyor, hesaplanacak yetenek seçiliyor. Ctrl+D penceresi item takılınca DPS, dayanıklılık (EHP), can ve dirençlerin nasıl değişeceğini gösteriyor.
- Doğruluk, 0.27.0 ile: PoB2'nin hata kayıtlarındaki 10 gerçek build'de, PoB2'nin kaydettiği 1141 değerin 1134'ü aynı. Kalan 7'si tek build'de ve PoB2 0.27.0'ın bilinen hatasından: Pure Brutality'nin %30 hasarı eksik (PoB2 #3014). 0.28.0'da düzeldi. 0.28.0 ile proje sahibinin karakterinde karşılaştırılan 118 değerin tamamı aynı; bir yayın takılma farkı da PoB2'yle birebir tuttu.
- Motor ayrı süreçte çalışır (yaklaşık 250 MB). İlk hesap birkaç saniye, sonrakiler 0,2 saniyenin altında. 10 dakika kullanılmayınca kapanır.
- Proje sahibi 24 Aralık 2026'da oyunda denedi, karşılaştırma çalışıyor.
- Bilinen fark: PoB2, yapıştırılan item'ın kalitesini %20'ye tamamlar; program item'ı gerçek kalitesiyle hesaplar.

## 1. Amaç

Path of Exile 2 oynarken kullanılan, Windows için küçük ve hızlı bir yardımcı program:

1. Item'ın pazar fiyatını oyundan çıkmadan gösterir.
2. Item, gem ve pasif değişikliklerinin DPS ve dayanıklılığa etkisini hesaplar.
3. İstenen sınıf, hedef ve bütçeye göre build geliştirir veya sıfırdan üretir.
4. Oyunda üstüne gelinen item, gem, skill ve pasiflerin Türkçesini gösterir.

Kullanıcılar: proje sahibi ve yakın arkadaşları. Diller: Türkçe ve İngilizce.

## 2. Verilen kararlar

| Konu | Karar |
|---|---|
| Oyun API key'i | Kullanılmayacak, GGG yeni başvuru almıyor |
| Hesap motoru | PoB2 motoru programa gömülecek, gerekirse değiştirilebilecek |
| Fiyatlar | "Ara"ya basınca programın içinde listelenecek |
| Ctrl+D | Bir kere basınca açılacak, basılı tutmak gerekmeyecek |
| Ctrl+T | Farenin üstünde durduğu şeyin açıklamasını seçili dilde gösterecek, kısayol değiştirilebilecek |
| Dil | TR, EN veya ikisi. Tek dil seçiliyken Ctrl+D ve Ctrl+T yalnızca o dili gösterir; ikisi seçiliyken Türkçenin altında İngilizcesi durur, arayüz Türkçe kalır |
| Unique araması | Kopyadan kopyaya değişen değerler baştan işaretli gelir |
| Corrupted | Her item'da "Fark etmez" ile açılır |
| Odak | Pencere açılınca oyun önde kalır; başka item'a geçip kısayola tekrar basmak yeter |
| Kapatma | Oyundaki pencere: Esc, çarpı veya oyuna tıklamak. Ana pencerenin çarpısı saatin yanına küçültür; simgeye sağ tık, Çıkış tamamen kapatır |
| Çalışma | Açıkken arka planda; arayüz F11 ile açılıp kapanır, kısayol değiştirilebilir |
| Lig | Ayarlardan seçilmez, Ctrl+D'ye basınca ekrandan okunur; okunamazsa son okunan lig, hiç okunmadıysa Conquerors of Wraeclast |
| Pencere yeri | Oyunun açtığı kartın hemen bitişiğinde, kartı kapatmayacak (kartın yeri ekrandan bulunur); içeriği kadar uzayacak, en fazla oyun yüksekliğinin %92'si. Yazılar ve pencere %80 boyutta, Ayarlar'dan değişir |
| Değer aralığı | Varsayılan min, item'daki değerin %10 altı; min ve max değiştirilebilir |
| Build isteği | Butonlarla seçilecek, ücretli yapay zeka gerekmeyecek |
| Yapay zeka API key'i | İsteğe bağlı; cümleyle istek yazmak isteyen kendi key'ini girer |
| Bütçe | Başlangıç / orta / sınırsız |
| Kapsam | Endgame ve levelling |
| Dağıtım | Kurulum dosyası ve otomatik güncelleme |

## 3. Arayüz

Dört sekme: **Pazar**, **Build**, **Patch Notları**, **Ayarlar**. Sade olacak, gelişmiş seçenekler kapalı gelecek.

**Ayarlar:** dil, kısayollar (Ctrl+D, Ctrl+T, F11), oyundaki pencerenin boyutu, item filtresi, düşme sesleri, güncelleme (değer yüzdesi ve ilan türü Ctrl+D penceresinde). İsteğe bağlı API key 3. aşamadan sonra.

**Türkçe modu:**
- Skill ve item adları İngilizce kalır, çünkü rehberler ve trade İngilizce.
- Çevrilen satırın İngilizcesi yalnızca TR+EN seçiliyken gösterilir.
- Özellik metinleri kalıp olarak çevrilir ("X% increased Attack Speed" bir kez çevrilir).
- Çevirisi olmayan satır İngilizce kalır.

## 4. Pazar (Ctrl+D)

**Akış**
1. Oyunda item'ın üstündeyken Ctrl+D'ye bir kere basılır.
2. Pencere item'ın yanında açılır, özellikler listelenir.
3. Kullanıcı özellikleri seçer, çıkarır (×) veya listeden yenisini ekler, min/max değerlerini değiştirir. İşaretlilerin hepsi ya da en az N tanesi aranabilir.
   Karakter yüklüyse item'ın DPS ve dayanıklılığa etkisi de yazar.
4. "Ara"ya basınca istek gider, ilanlar ve fiyatlar listelenir.
5. "Sitede aç" aynı aramayı tarayıcıda açar. Satıcı adına basınca o satıcının aramaya uyan ilanları açılır. Arama adresin içinde gider, istek limitinden düşmez.

**Exiled Exchange 2'ye (EE2) göre hedefler**
- **Hız:** Electron yerine Windows'un WebView2'sini kullanan küçük bir `.exe`.
- **İstek limiti:** Sitenin bildirdiği gerçek limite uyulur. Limit dolunca kalan süre gösterilir.
- **İlk sonuçlar:** İlk 10 ilan gelir gelmez gösterilir.
- **Tekrar arama:** Aynı arama kısa süre hafızada tutulur.
- **Aranamayan özellik:** Sessizce atlanmaz, listede kutucuksuz düz satır olarak durur.
- **Sonuç çıkmazsa:** Aramayı tek tıkla gevşeten düğmeler gelir.

Fiyatların gelme süresi trade sitesine de bağlıdır. Sitenin limiti aşılamaz.

## 5. Açıklama gösterme (Ctrl+T)

Oyunda bir şeyin üstüne gelip Ctrl+T'ye basınca açıklaması seçili dilde yanında açılır. Oyuna yama yapılmaz.

| Ne | Olur mu? | Yöntem | Aşama |
|---|---|---|---|
| Item'lar | Evet | Oyunun Ctrl+C ile verdiği metin | 1 |
| Envanterdeki gem'ler | Evet | Aynı yöntem | 1 |
| Skill panelindeki gem'ler | Evet | Metin kopyalanamazsa kart ekrandan bir kez okunur, bilinen gem'lerle eşleştirilir | 1 |
| Pasif ağacı | Evet | Oyun metin kopyalatmaz; kart ekrandan bir kez okunur, bilinen pasiflerle eşleştirilir | 2 |
| Atlas'taki harita simgeleri | Evet | Kart ekrandan bir kez okunur, bilinen simgelerle eşleştirilir | 3 |
| Sekhemas ve Trial of Chaos kartları, Alt ile açılan terim kutuları | Evet | Kart ekrandan bir kez okunur, bilinen adlar ve cümlelerle eşleştirilir | 3 |
| Görev, NPC diyaloğu, buff ikonları | Kısmen | Ekrandan okuma, hata payı daha yüksek | İsteğe bağlı, sonra |

- Item, gem, skill ve pasif çevirileri programla birlikte gelir, internetsiz çalışır.
- Görev, diyalog ve menüler oyunun kendi Türkçesinden gelir; resmî karşılığı olmayanı programın içindeki internetsiz motor çevirir.
- Ekrandan okuma yalnızca tuşa basınca bir kez çalışır, ekran sürekli izlenmez.
- GGG ekran okumayı sınırlıyor. Kurala göre ekran, her tuş basışında en fazla bir kez okunabilir; lig okuma ve Ctrl+T buna uyar.

## 6. Hesap motoru

- PoB2 (Path of Building Community, PoE2) MIT lisanslıdır. Kopyalanabilir, değiştirilebilir ve dağıtılabilir. Lisans metni programda yer almalıdır.
- Kendi değişikliklerimiz ayrı bir katmanda tutulur. Böylece PoB2 güncellemeleri alınırken düzeltmelerimiz kaybolmaz.
- Karakter, PoB2'nin kayıtlı dosyasından veya PoB2 koduyla yüklenir. Program karakteri oyundan kendisi okumaz.
- Item karşılaştırma: DPS, can, resist ve dayanıklılık farkı.

Programdaki PoB2 sürümü 0.28.0, pasif ağacı 1.0. Yaklaşık 590 aktif skill, 660 support ve 5.440 pasif node bulunuyor. Doğruluk testi: [Nerede kaldık](#nerede-kaldık).

## 7. Build üretici

**Seçimler:** sınıf, hedef (hızlı push / boss / dengeli), bütçe, endgame veya levelling.

**Build türleri**

| Etiket | Nasıl çıkar |
|---|---|
| **Geliştirilmiş** | İnternetteki build alınır; pasif, support ve item'larda daha iyisi varsa değiştirilir |
| **Özgün** | Program sıfırdan üretir; "denenmemiş, yalnızca hesaplandı" diye belirtilir |

**Çalışma şekli**
1. Uygun kaynaklardan güncel build'leri toplar.
2. Skill, support, pasif ve item değişikliklerini dener, her denemeyi motorda hesaplar.
3. En iyi 3 build'i karşılaştırmalı gösterir.
4. Arka planda çalışır, istendiğinde durdurulur.

**Kurallar**
- İnternetteki build olduğu gibi getirilmez. Her değişikliğin nedeni ve etkisi yazılır.
- Daha iyisi bulunamazsa bu açıkça söylenir.
- Boss ayarları tüm build'lerde aynıdır.
- Mana'sı yetmeyen, resist'i eksik veya gerçekçi olmayan koşullara dayanan build elenir.

**Çıktı**
- Pasif ağacı ve alınma sırası
- Skill ve support'lar
- PoB2 kodu
- Öncelik sırasına göre item'lar
- Her item'da özellikler: **şart / iyi olur / fark etmez**, gereken tier ile

Örnek biçim (değerler temsilidir):

| Sıra | Item | Şart | İyi olur | Fark etmez |
|---|---|---|---|---|
| 1 | Silah | Fiziksel hasar T2+ | Crit | Accuracy |
| 2 | Kolluk | Saldırı hızı T2+ | Can, resist | Mana |

Öncelik, o özellik çıkarıldığında kaybedilen DPS ve dayanıklılıkla belirlenir. Listedeki item tek tıkla pazarda aranabilir.

**Levelling:** Seviye aralıklarına göre gem, support ve pasif sırası; hangi seviyede hangi item'ın yenileneceği.

## 8. Maliyet hesabı

- "Maliyeti hesapla"ya basınca başlar, item'ları önem sırasıyla arar.
- Sahte ucuz ilanlar yüzünden en ucuz ilan değil, ilk ilanların ortancası alınır.
- Item başına fiyat ve toplam gösterilir.
- Fiyat, yeni özelliği taşıyıp takılı item'ın olabildiğince çok özelliğini koruyan ilanlardan alınır; kaç özelliğin korunduğu yazılır.
- Bütçe aşılırsa en az kayıpla neyin sonraya bırakılacağı önerilir.
- İlanı olmayan item için fiyat uydurulmaz, "bulunamadı" yazılır.
- İstek limiti yüzünden birkaç dakika sürebilir.

## 9. Kurulum ve güncelleme

- Tek kurulum dosyası, otomatik güncelleme.
- Program imzasız olacağı için Windows ilk açılışta uyarı gösterebilir.
- Oyuna büyük yama geldiğinde motor ve veriler güncellenir.

## 10. Güvenlik sınırları

- Oyun dosyalarına ve belleğine dokunulmaz.
- Otomatik oynama, mesaj atma ve satın alma yok.
- Ctrl+D ve Ctrl+T yalnızca üstünde durulan şeyin metnini kopyalatır; pano yalnızca o anda okunur.
- Ctrl+D ve Ctrl+T'de ekran basış başına en fazla bir kez okunur: Ctrl+D'de lig ve kartın yeri için, Ctrl+T'de kartı tanımak ve yerini bulmak için.
- Ödül fiyatları açıkken (varsayılan) ekran, yalnızca oyun öndeyken, saniyede bir iki kez alınır ve Kalguuran Expedition ödül paneli aranır. Yazı okuma yalnızca panele benzeyen alan bulununca çalışır. Ayarlar'dan kapatılır.
- Görüntü hiçbir durumda kaydedilmez ve gönderilmez.
- Trade sitesine arama isteği kullanıcı "Ara", "10 ilan daha", "Pazarda ara" veya "Maliyeti hesapla"ya basınca gider. Maliyet hesabı tek basışla birden çok arama yapar (yuva başına birkaç istek), istek hakkı dolunca bekler ve durdurulabilir; para birimi kurlarını poe.ninja'dan ister, istekte yalnızca lig bulunur. Tek istisna (proje sahibinin kararı, 24 Aralık 2026): ödül panelinde görünen skill'ler birer birer kendiliğinden aranır; istek hakkının en çok yarısı kullanılır ve sonuç 3 saat saklanır. Program açılırken yalnızca lig listesi ve patch notları (PoE2 Wiki) istenir. Ödül paneli görününce poe.ninja fiyatları indirilir, en çok yarım saatte bir yenilenir; istekte yalnızca lig ve item türü bulunur. PoB2 bağlantısı yapıştırılırsa kod o siteden indirilir.
- PoB2'nin klasöründen yalnızca kayıtlı build'ler ve ayarlardaki kayıt klasörünün yeri okunur; giriş bilgileri kullanılmaz, dosyalar değiştirilmez. "Karakterimi güncelle" PoB2'yi yalnızca açar veya öne getirir, içindeki düğmelere basmaz.
- `POESESSID` istenmez.

**Kalan risk:** Trade sitesinin arama API'si GGG'nin resmi dokümanında yok ve GGG dokümanda olmayan adreslerin kullanımını yasaklıyor. Birçok yaygın araç yine de kullanıyor. Risk düşük tutulur ama sıfır değildir. Programı kullanacak arkadaşların da bunu bilmesi gerekir.

## 11. Bilinen sınırlar

- Tüm kombinasyonlar denenemez. Sonuç "kesin en iyi" değil, "bulunan en iyi"dir.
- Push hızı tam hesaplanamaz; hareket hızı, alan ve saldırı süresinden puanlanır.
- PoB2'nin yanlış hesapladığı skill bizde de yanlış çıkar, düzeltmemiz gerekir.
- Özgün build'ler oyunda denenmeden güvenilir sayılmaz.
- Her site otomatik okumaya izin vermez. İzin vermeyenlerde link veya PoB kodu elle yapıştırılır. Uygun kaynaklar 3. aşamanın kalanında belirlenecek.

## 12. Yapım aşamaları

| Aşama | İçerik | Bitti sayılması için |
|---|---|---|
| 1 | Pazar, item ve gem'lerde Ctrl+T, kurulum, güncelleme, TR/EN | Ctrl+D ve Ctrl+T oyunda çalışıyor, fiyatlar trade sitesiyle aynı |
| 2 | PoB2 motoru, item karşılaştırma, pasiflerde Ctrl+T | Sonuçlar PoB2 programıyla aynı, pasiflerin Türkçesi açılıyor |
| 3 | Endgame build geliştirme, item öncelikleri, maliyet | Geliştirilen build PoB2'de açılıyor, kazanç doğrulanıyor |
| 4 | Levelling | Seviye aralıklarına göre tam plan çıkıyor |
| 5 | Özgün build üretimi | Üretilen build eleme kurallarından geçiyor, oyunda deneniyor |

Her aşama sonunda çalışan bir sürüm teslim edilir. Sonraki aşamaya onayla geçilir.

**İş bölümü:** Kodu Claude yazar. Program oyunla birlikte Claude tarafında denenemez; Windows'ta oyun içi testi proje sahibi yapar ve hataları bildirir.

## 13. Kaynak projeler

- Path of Building Community (PoE2), MIT: https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2
- Exiled Exchange 2, MIT (referans): https://github.com/Kvan7/Exiled-Exchange-2
- PoE2 Wiki, CC BY-NC-SA (patch notları; omen ve para birimi açıklamalarının denetimi): https://www.poe2wiki.net
- poe2db (Atlas simgelerinin adları ve İngilizce açıklamaları): https://poe2db.tw/us/Waystones
- GGG geliştirici dokümanı: https://www.pathofexile.com/developer/docs

### Expedition rotası (26 Aralık 2026, 0.4.4)

(Rota çizimi 0.4.7'de kaldırıldı; tuşların güncel hâli dosyanın sonunda, "Rota yerine sıra".) Expedition sekmesinden başlatılır. Tab haritasındaki işaretler ekran görüntüsünden tanınır (`mapicons.rs`), oyuncu yürüdükçe parçalar birleştirilir. Bulunan her işaretin çevresi görülünce "Harita okundu" yazar. Bütün remnant'lar rotaya girer; kullanıcı yalnızca istemediklerini F5 ile çıkarır, detonatörün üstünde F6 ile rotayı çizdirir; detonatör haritada bir kez gösterilir, F7 yerini değiştirir. Uzaklık oyunda ölçüldü, ama proje sahibi rotayı biraz uzun buldu: varsayılan, ölçülenin %92'si, sekmedeki sürgüyle değişir (ölçülen: uzaklık 149, patlama yarıçapı 48,5 piksel; koda gömülü, yalnızca tablet/Logbook artışı yazılır). Patlayıcı sayısı ekrandaki kutudan okunur ve haritada görülen en büyük sayı kullanılır (`route.rs`, `expedition.rs`). İstenmeyen remnant'lardan kaçılır. Tuşlar yalnızca harita okunurken çalışır; oyuna tuş gönderilmez. Duvarları gösteren mor çizgiler de okunur (`walls.rs`); mesafeler duvarın etrafından dolaşan yol boyunca ölçülür ve yol öyle çizilir. Patlamanın duvarın arkasına geçip geçmediği oyunda doğrulanmadı; geçtiği varsayılıyor.

Oyunda denenmesi bekleniyor. Tahmin olanlar: mavi X işaretlerinin ne olduğu (sandık gibi sayılıyor), 1440 dışındaki ekran yükseklikleri. Uzaklık artışı yalnızca tablet ve Logbook'tan gelir; Atlas ağacında ve remnant'larda yoktur.

Oyunda bakılacaklar (proje sahibi):
1. Panelini açınca doğru taş işaretleniyor mu, yalnızca seçilenler mi görünüyor?
2. F6'dan sonra sıra yalnızca seçilenlere mi yazılıyor, mantıklı mı?
3. Yürürken numaralar haritayla birlikte kayıyor mu, takılıyor mu?

**Rünler (`runes.rs`):** Taşın sarı çerçeveli yuvasındaki rün, zincirde sonra patlayanların canavarlarına da geçer; aynı rün iki kez sayılmaz. Panel açılınca ödül adından rün dizisi bulunur (`rune-recipes.json`, poe2db, 301 tarif), sarı yuva görüntüden okunur. Taş, karakterin haritadaki yerinden (ekranın ortası, üstten 700 piksel) bulunur. Rota önce en çok taşı alır; sonra artan patlayıcıları sıraya harcar: Opulent (3), Power (3) ve Time (2) geçiren taşlar öne, çok rünlü taşlar sona. Öteki rünlerin payı 0,5'tir (0.4.4'te yoktu; o yüzden iyi rün geçiren taş olmayınca 7 rünlü taş ilk patlıyordu). Yan yana iki taşta panel, ödülleri okunmuş taşa uymuyorsa ötekine yazılır (0.4.5). Bu ağırlıklar ve rün için en çok 0,5 divine'lık ödülden vazgeçilmesi bizim seçimimizdir, ölçülmedi. Bond, Life ve tehlikeli rünler önerilmez. Bir ödül görüntüsündeki 11 satırın hepsi doğru okundu; taşın haritada bulunması oyunda denenmedi. Kaynaklar rünün hangi sırayla geçtiği dışında ayrıntılarda çelişiyor.

### Türkçe oyun (27 Aralık 2026, 0.4.6)

PoE2 1.0'da resmî Türkçe geldi; oyun Türkçeyken kopyalanan item da Türkçe. `client-tr.ts` bu metni girişte İngilizceye çevirir, gerisi (fiyat arama, karşılaştırma, Ctrl+T) İngilizce metinle çalışır. Sözlük (`client-tr.json`) oyunun kendi dosyalarından üretilir: `tools/build-client-tr.mjs`. Oyunun henüz çevirmediği özellikler Türkçe oyunda da İngilizce durur ve olduğu gibi okunur. Büyülü item'da yalnızca temel ad çevrilir. Gerçek Türkçe oyun kopyasıyla denenmedi (örnekler İngilizcelerinden üretildi). Ekrandan okunan yerler henüz yalnızca İngilizce: ödül fiyatları, Expedition rünleri, lig adı, item dışı kartlarda Ctrl+T.

`game.rs` kopyalamadan önce panoyu boşaltır ve yalnızca item metnini kabul eder; eski kopya yeni item sanılmaz. "En çok ne kazandırır?" düğmesi hesap sürerken bölümü ve süreyi yazar (oyun açıkken 1-3 dakika sürüyor, düğme gri kalınca takıldı sanılıyordu).

### Denemeler ve terim kutuları (26 Aralık 2026, 0.4.4)

Ctrl+T artık Sekhemas oda kartlarını, Boon, Affliction ve Trial of Chaos özelliklerini (`trials-tr.json`: 216 kayıt, 550 cümle) ve Alt ile açılan terim kutularını (`terms-tr.json`: 904 terim, 1716 paragraf) çevirir. Kutular `keywords.ts` içinde adından ve açıklamasından tanınır, asıl kartın altına eklenir. Escape Trial oda kartı gerçek ekran görüntüsüyle denendi, üç satırı da çevrildi. Terim kutuları yalnızca taklit ekranla denendi; gerçek bir Alt görüntüsü bekleniyor. Item'larda metin oyundan kopyalanır, altına eklenecek terim kutuları ekrandan okunur. Açıklama tuşu Alt basılıyken de çalışır (Ctrl+Alt+T).

### Waystone, tablet, rün birikmesi ve unique'ler (27 Aralık 2026, 0.4.7)

**Rehber** (`src/core/expedition-guide.ts`, `src/ui/guide.ts`): proje sahibi istedi. Önerilen özellikler ve hazır aramalar burada durur; yeni yamada önce bu dosyaya bakılır.
- Waystone: T15, sırayla Canavar Etkinliği, Canavar Nadirliği, Item Nadirliği (30/30/20, güçlüsü 40/40/30). Etkinliğin ilk sırada olmasında kaynaklar aynı görüşte; sürü büyüklüğünde değil.
- Tablet: ek Verisium taşı, onunla birlikte ek rün; logbook için logbook miktarı ve Runic Monster işareti. Yalnızca 10 kullanımı duranlar aranır, çünkü en ucuz ilanların çoğunda 3-6 kullanım kalmış.
- 27 Aralık fiyatları (10 kullanımlık, en ucuz): ek taş 29 chaos, ek taş ve ek rün 11 divine, logbook 1-2 exalted. Bunlar hızla değişir, programa yazılmadı.
- Kaynaklar: 0.5.5, 1.0 ve 1.0.1 yama notları, Maxroll (1.0), AOEAH, MMOSO, ExpCarry (0.5.5). Tablet biriktirme kuralı 0.5.5 notlarından; sonraki notlarda değiştiği yazmıyor.

**Rünlerin birikmesi** (`runes.rs`, `route.rs`): proje sahibi en önemli şeyin bu olduğunu söyledi. Taşın kazancı = dalga sayısı x (kendi rünleri + önceki taşlardan geçen farklı rünler) x (önceki her taş için +%50 nadirlik); Power varsa rünlerin payı 1,5 kat; Power'ın kendi puanı yoktur (0.4.7'de ayrıca 3 puanı vardı, iki kez sayılıyordu; 7 rünlü taş ikinci sıraya geliyordu, 0.4.8'de düzeltildi). Aynı rün iki kez sayılmaz. Bir taşta iki sarı rün olabiliyor (oyundan görüldü), hepsi okunur. +%50 AOEAH'nin rehberinden; rünlerin ağırlıkları (Opulent 3, Time 2, Oath 1,5, Bond ve Death 0,8, Wisdom 0,3) resmî değil, kaynaklardaki sıralamadan çıkarılmış tahminlerdir. Öteki bütün rünler 0: poe2db'ye göre yalnızca zorluk katarlar (Earth dikit, Sky hortum çıkarır). Önce onlara da puan veriliyordu; bu yüzden Earth geçiren 2,9 exalted'lık Regal Orb, 7,4'lük Glassblower's Bauble yerine önerilmişti.

**Rotanın yanıp sönmesi:** rota penceresi programın okuduğu görüntüye de giriyor, numaralar taşları kapatınca harita tanınmıyor. İlk düzeltme işlemedi: Windows, ekran görüntüsünden gizlemeyi tıklama geçiren pencerede reddediyor (hata 8). Artık gizleme önce isteniyor; ayrı bir test penceresinde gerçekten gizlediği görüldü, programda ve oyunda henüz doğrulanmadı. Oyuncunun aldığı ekran görüntülerinde de rota görünmez; görünüyorsa gizleme çalışmıyordur.

**Ödül önerisi** (`runes::choose`): önerilen ödül panelde yeşil ★ ile, rota çizilince taşın altında yazar. Bütün taşlar birlikte değerlendirilir: ödüllerin fiyatı + dalga, rün ve nadirlik kazancı. Kazancın divine karşılığı (`DIVINE` = 0,01) rehberlerdeki "başta geçen Opulent 6 rünlü taşa yaklaşık 1 divine getirir" sözünden çıkarılmış tahmindir.

**Rota yerine sıra** (27 Aralık 2026): proje sahibi rotayı kendisi çiziyor; haritada yalnızca taşların yanında patlatma sırası (1, 2, 3...), seçilecek ödül ve detonatör gösterilir. Sıra yine `route.rs`'in duvarlara ve menzile uyan rotasından gelir, rota çizilmez. Rotaya çizim olarak geri dönülmesin. Aynı gün yer çıkarma (F5), rota çizme (F6) ve sıfırlama (F8) tuşları kaldırıldı: F5 haritayı okur (okunmuş harita varsa ikinci basış ister), sıra kendiliğinden hesaplanır ve yeni panel okundukça yenilenir. F7 ile detonatör gösterilmezse her taştan başlamak denenir, en çok kazandıran alınır (`Task::from_any_stone`). Yukarıdaki F5/F6/F8 anlatımları eskidir. 0.4.8: sıra ancak bütün taşların rünleri okununca çıkar; okunmamışlarda "?" yazar, okunamayan taş kalırsa F7 okunanlarla sıralar. **0.4.9 (bunun yerine geçti):** proje sahibi yalnızca kendi seçtiği taşların sıralanmasını istedi. F5 başlatır, paneli açılan taş seçilmiş sayılır, F6 (Bitir) yalnızca onları sıralar (`runes::order`: bütün sıraların en iyisi; toplam kazanç %5'ten fazla düşmüyorsa en çok rünlü taş sona alınır). Haritada yalnızca seçilenler işaretlenir. Uzaklık, yarıçap, detonatör (F7), patlayıcı sayısı, harita yüzdesi ve duvarlar kaldırıldı; `route.rs` ve `walls.rs` silindi (0.4.8 commit'inde duruyor). Bu bölümde ve yukarıda bunlarla ilgili anlatımlar tarihçedir.

**Beyaz çizgili haritalar** (`walls.rs`): duvar bulma yalnızca mor çizgileri tanıyordu, bazı haritaların çizgisi ince ve beyaz olduğu için rota dağların içinden geçiyordu. Artık iki renk ayrı toplanır, hangisi çoksa o kullanılır. Beyaz çizgi genişletilmez (dar geçitler kapanıyordu) ve haritanın dışı duvar sayılır. Proje sahibinin elle temizlenmiş ekran görüntüsünde 24 yol parçasının 23'ü duvara değmedi, kalan biri incelenmedi; gerçek oyunda henüz denenmedi.

**Unique işaretleri** (`uniques.rs`, `icons.rs`, `labels.rs`): fiyatlar ve simgeler poe.ninja'dan. Simge eşleştirme yapay ekranlarda 86 değerli item'ın 85'ini buldu, yanlış işaret çıkmadı. Gerçek envanter, Tribute ve yerdeki etiketlerle ayarlanması gerekiyor.

**Oyunda bakılacaklar**
- Tab haritasında numaralar yanıp sönmeden duruyor mu, okunuyor mu
- İki sarı rünlü taşın paneli açılınca ikisi de okunuyor mu
- Rehberden waystone ve tablet arama, ilana tıklayınca sitenin açılması
- Unique: yerde, envanterde ve Tribute'ta fiyat yazıyor mu, giyilende yazmıyor mu (kullanıcı istemedi; `uniques.rs` içindeki `worn` paneldeki yere bakar, gerçek envanter görüntüsüyle ayarlanmadı), yanlış yere yazıyor mu

### Ekrandaki her yazı ve trade sınırları (31 Aralık 2026, 0.4.12 için)

**Çeviri:** Ctrl+T farenin altındaki yazıyı önce `game-tr.json`'da arar (35.531 resmî metin; `tools/build-game-tr.mjs`), eşleştirme `game-text.ts` (temiz yazıda %97, harflerin %3'ü yanlışken %95). Bulunamayan satırı `public/translator` içindeki Bergamot motoru çevirir (Firefox Translations modeli, MPL-2.0, 26 MB, internetsiz), satırın başına ≈ konur. Motor gerekince açılır, 3 dakika kullanılmayınca kapanır. Oyunda denenmedi.

**Trade sitesi:** Girişsiz aramada ağırlık sınırı 100 (`weight`, `fitSearch`). Yazılı sınırlar: arama 5/10 sn, 15/60 sn, 30/5 dk, 300/6 saat; ilan 12/4 sn, 16/12 sn, 50/5 dk, 1000/6 saat. Bunun dışında kuralını yazmayan, bütün siteyi kapsayan bir 429 daha var (31 Aralık 00:39'da 600 sn; son 5 dakikada 5 arama ve 5 ilan isteği vardı), sebebi bilinmiyor; gelince her istek durur. Para birimi değişimi girişsiz "Unauthorized" veriyor; unique, para birimi ve gem fiyatı bu yüzden siteye sorulmadan poe.ninja'dan yazılır. Hatalar `trade-errors.log` dosyasında.

### Expedition sadeleşti, Ctrl+D düzeltmeleri (1 Ocak 2027, 0.4.13)

- Expedition sekmesi, waystone ve tablet rehberi, F5/F6 ile taş sıralama ve haritanın üstündeki çizim proje sahibinin isteğiyle silindi. Yukarıda bunları anlatan bölümler geçmiştir.
- "★ Bunu seç" (`runes.rs`) sarı yuvadaki rünün poe2mt.com/app/expedition/runes sayfasındaki tier'ına göre seçiyor: Opulent, Power (ötekileri ikiye katlar), Death, Bond, Time, Oath, Rebirth; B ve C puan almaz. Ağırlıklar ve fiyatla karşılaştırma tahmindir. Önceki taşlardan geçen rünler bilinmez.
- Ctrl+D: basılı fare tuşu tıklama sayılmıyor, kopyalama birkaç kez deneniyor, oyun önde değilse öne alınıyor, başka programın tuttuğu tuş yeniden deneniyor. Sonuçlar `hotkeys.log` dosyasında.
- Oyunun item satırlarına koyduğu görünmez karakterler (U+200B) temizleniyor; Expedition Tablet'in Logbook satırı bu yüzden tanınmıyordu.
- Oyunda denenecek: birkaç panelde öneri, Ctrl+D'nin hep açılması, aynı tabletin Türkçesi.

### Para birimi fiyatları ve Gereken Seviye (2 Ocak 2027, 0.4.14)

- `coins.rs` fiyatları ve resimleri poe.ninja'dan alır (saatte bir), `icons.rs` içindeki `scan_all` ekranda tanır. Ekrana yarım adım kaydırılmış dört görüntüyle bakılır, bulunanın komşu kareleri ayrıca denenir. Greater ve Perfect aynı resmi kullanır, köşedeki II ve III'ten ayrılır. Resmi aynı, fiyatı farklı olanlara fiyat yazılmaz.
- Yapay ekranda 496 resmin 488'i doğru, 7'si kaçtı, 1'i karıştı (`finds_real_coins`). Oyun sahnesinde bir bakış 0,2-0,35 saniye, dolu stash'te 2 saniye kadar.
- Ctrl+D listesinde Gereken Seviye (`req_filters.lvl`): işaretsiz gelir, max item'ın kendi seviyesidir.
- Oyunda denenecek: para birimi sekmesi (kare boyu farklı olabilir), FPS etkisi. Quad sekme desteklenmiyor.

### Item filtresi, düşme sesleri, relic (2 Ocak 2027, 0.4.15)

- `filter.rs` NeverSink'in 7 çeşidini GitHub'dan indirip oyun klasörüne yazar, eskileri `filter-backup` klasöründe saklar. Çeşit oyundan seçilir. Fubgun'ın güncel filtresi yalnız oyunun sitesinden alınabildiği için sayfa açılır.
- Seçilen item'lar için filtrenin başına, `OZEL` işaretleri arasına kural eklenir; ses dosyası `asistan-` önekiyle oyun klasörüne kopyalanır. Filtre güncellenince kurallar silinir, program açılışta yeniden ekler. Follow ile alınan filtrelerde çalışmaz.
- Programla ses dosyası gelmez, herkes kendi sesini yükler.
- Para birimi fiyatları ayrı iş parçacığında: envanterin açıldığı dar bir şeritten anlaşılır, daha önce görülen item'lar hemen tanınır.
- Relic özellikleri trade sitesinde `sanctum` grubunda.
- Oyunda denenecek: envanterde fiyatın çıkma hızı, FPS etkisi, relic araması, yüklenen sesler.
