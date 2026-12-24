# MailSender 1.0 – Kullanım

Bu sayfa mail tanımlamayı, mailin görünümünü ve takibi anlatır. Kurulum için [KURULUM.md](KURULUM.md) sayfasına bakın.

## 1. Mail oluşturma

Mail içerikleri **Mailler** sayfasında oluşturulur. **Yeni mail**'e basın (kurulum sihirbazının sonundaki **İlk maili oluştur** da aynı yere gelir).

**Yeni mail adım adım hazırlanır:** **Veri kaynağı → Koşullar → Gönderim ve alıcılar → İçerik → Dene ve aktif et**.

- Üstteki adım göstergesi nerede olduğunuzu gösterir; geçtiğiniz adımlara üzerine tıklayarak dönebilirsiniz. Alttaki **Geri** ve **İleri** ile adımlar arasında gezinirsiniz.
- Bir adımda eksik varsa (tablo seçilmedi, alıcı yok, kolonlar henüz okunmadı…) **İleri** kapalıdır ve altta ne gerektiği yazar.
- **İçerik** adımına geldiğinizde konu ve mesaj boşsa kullanılabilir bir örnekle doldurulur; dilediğiniz gibi değiştirin.
- Son adımda **Eşleşen kayıtları say** ve **Örnek mail gönder** ile deneyip maili **Aktif** veya **Pasif** olarak kaydedersiniz. Aktif kaydedilen mail, koşula o an uyan kayıtlarla hemen bir kez gönderilir; bu adımda bu yazar. Servis çalışmıyorsa da uyarı çıkar.
- **Vazgeç** yeni maili (onay sorduktan sonra) siler.

Kaydedilmiş bir mail sonradan açıldığında tüm bölümler tek sayfada, yukarıdan aşağıya düzenlenir. Eksik bir şey varsa düzenleyicinin üstünde "Tamamlanması gerekenler" şeridi görünür. Bölümler:

1. **Genel**: mailin adı ve **Aktif/Pasif** anahtarı. Maili hazırlarken pasif tutun, denedikten sonra açın.
2. **Veri kaynağı**:
   - **Tablo veya view**: kutuya tablo adının bir kısmını yazın (ör. `temin`), çıkan listeden seçin.
   - **SQL sorgusu**: JOIN içeren bir SELECT yazın ve **Sorguyu doğrula**'ya basın. Örnek:
     ```sql
     SELECT t.id, t.tahsis_bitis, i.adi AS il, c.adi AS ilce
     FROM ts_temin_bilgileri t
     LEFT JOIN iller i ON i.id = t.il_id
     LEFT JOIN ilceler c ON c.id = t.ilce_id
     ```
     Kolonlara kısa ve tekil adlar verin (`AS il`); koşullar ve mail bu adlarla çalışır.
3. **Koşullar**: maile hangi kayıtların gireceğini belirler. Her satır **kolon · işlem · değer**dir, ör. `yr_onay_trh` · bu tarihten sonra · `01.01.2025` → onay tarihi 1 Ocak 2025'ten sonra olan kayıtlar. Koşulların **hepsi** sağlanmalıdır (VE). Koşul eklemezseniz kaynaktaki tüm kayıtlar maile girer. Daha karmaşık mantık gerekiyorsa SQL sorgusunun `WHERE` kısmına yazın.
   - **İşlemler kolonun türüne göre listelenir.** Tarih kolonlarında *bu tarihten sonra*, *bu tarih veya sonrası*, *bu tarihten önce*, *bu tarih veya öncesi*, *bu tarihte*, *bu tarih dışında*, *kalan süre*; sayı kolonlarında *eşittir, büyüktür, küçüktür…*; metin kolonlarında *eşittir, içerir, ile başlar…*; hepsinde *boş* ve *dolu*.
   - **Tarihler `GG.AA.YYYY` biçiminde yazılır** (ör. `01.01.2025`); saatli kolonlarda isterseniz saat de eklenir (`01.01.2025 14:30`). Geçersiz bir tarih (ör. `31.02.2025`) kutunun altında kırmızıyla belirtilir ve düzeltilene kadar ilerlenemez. Sayılar binlik ayraç olmadan yazılır (`1500`, ondalık için `12.5`).
   - Kolon veri kaynağından kaldırılmış veya adı değişmişse koşulun altında "kolonu veri kaynağında yok" yazar; kayıtları ayırt eden kolon ve mailde gösterilecek kolonlar için de aynı denetim yapılır.
   - Önceki sürümden kalan bir ayarda tarih noktalı biçimde kayıtlıysa (ör. `01.01.2025`) kutunun altında "Tarihi kutuya yeniden yazın" uyarısı çıkar: veritabanı ayarına göre gün ile ay yer değiştirebilir. Program değeri kendiliğinden değiştirmez; siz yeniden yazıp kaydettiğinizde koşul değişmiş sayılır ve mail bir kez gönderilir.
   - **Kalan süre**: bir tarih kolonu seçip işlem olarak "kalan süre: önümüzdeki"yi seçin, sayıyı ve birimi (gün, hafta, ay, yıl) girin. Tarihi **bugün ile bugünden itibaren N birim sonrası arasında** olan kayıtlar seçilir; tarihi geçmiş ve boş olanlar dahil edilmez. Süre her gün yeniden hesaplanır. Örnek: `yr_bitis_trh` · kalan süre: önümüzdeki · `1` `ay` → bitiş tarihine 1 aydan az kalan ruhsatlar. Yalnızca tarih (date, timestamp) kolonlarında kullanılabilir.
   - Kalan süre ve sabit koşullar birlikte kullanılabilir, ör. `yr_veren_kurum_adi` eşittir `Çankaya Belediyesi` **ve** `yr_bitis_trh` kalan süre `30 gün`.
   - Koşulların altında **Maile girecek kayıtlar** başlığıyla koşulların düz Türkçe hali (ör. "yr_bitis_trh: bugün ile 30 gün sonrası arasında") ve **koşula şu an kaç kaydın uyduğu** yazar. Sayı, koşulu değiştirdikçe kendiliğinden güncellenir (yalnızca sayma sorgusu çalışır). Hiç kayıt uymuyorsa hangi koşulun kayıtları elediği de gösterilir.
4. **Gönderim**: her mail, gönderim anında koşula uyan **tüm** kayıtları **tek bir mailde tablo olarak** gönderir; kayıtların tamamı ayrıca **Excel ve PDF** olarak eklenir. Kayıt başına ayrı mail gönderilmez. **Mail ne zaman gitsin?** sorusuna üç cevaptan biri seçilir:
   - **Yeni kayıt gelince**: servis veritabanına kısa aralıklarla bakar (Servis ayarındaki kontrol aralığı, varsayılan 30 sn). Koşula daha önce olmayan bir kayıt girdiğinde (yeni eklenen veya güncellenerek koşula giren), o an koşula uyan tüm kayıtlar hemen tek mailde gönderilir. Koşuldan kayıt çıkması mail göndermez. Yeni kaydı tanımak için tablonun **birincil anahtarı** kendiliğinden kullanılır ("Yeni kayıtlar "id" kolonuyla tanınır"). Birincil anahtar yoksa (ör. SQL sorgusu) **Kayıtları ayırt eden kolon**'u siz seçersiniz: her kaydı tekil tanımlayan kolon (genellikle `objectid` veya `id`).
   - **Belirli gün ve saatte**: seçilen günlerde ve saatte (ör. hafta içi her gün 08:00) o an koşula uyan tüm kayıtlar gönderilir; yeni kayıt olmasa da.
   - **İkisi de**: yeni kayıt gelince hemen, ayrıca seçilen gün ve saatte tam liste.
   - Bölümün altındaki mavi kutu seçiminizi düz Türkçe özetler, ör. "Mail aktif edildiğinde hemen bir kez, sonra hafta içi her gün saat 08:00'de gider. Her mailde o an koşula uyan tüm kayıtlar yer alır (şu an 700)."
   - Önceki sürümden gelen ve iki gönderimi de kapalı bir mailde hiçbir seçenek seçili görünmez ve sarı uyarı çıkar: mail yalnızca tanımı değişince gider. Bir seçenek seçin.
   - **Koşula uyan kayıt yoksa da gönder** (gün ve saatli gönderimde görünür): işaretliyse gönderim anında (seçilen gün ve saatte veya mail aktif edildiğinde) kayıt olmasa da mail gider ("0 kayıt"); işaretli değilse gönderilmez ve log'a yazılır. "Yeni kayıt gelince" gönderimi kayıt yokken zaten tetiklenmez.
   - Tarih koşulu saatli bir kolonda (timestamp) yalnızca tarihle yazılırsa gün üzerinden karşılaştırılır: "bu tarihte 01.01.2025" o günün tamamını, "bu tarih veya öncesi" o günün sonuna kadarını kapsar.
   - Kaydettiğinizde mail hemen gidecekse bölümün altında sarı bir uyarı çıkar (bkz. Gönderim davranışı).
5. **Alıcılar**:
   - **Kime** ve **Bilgi (CC)**: mailin gideceği adresler, virgülle ayrılır.
   - Geçersiz adresler atlanır ve log dosyasında belirtilir.
6. **Mail içeriği**:
   - **Konu** ve **Mesaj**: `{{kayit_sayisi}}` listedeki kayıt sayısıyla, `{{tarih}}` bugünün tarihiyle değiştirilir; mesajdaki `{{tablo}}` kayıt tablosunun yerini belirler. Bunları elle yazabilir veya mesajın altındaki **Ekle:** düğmeleriyle ekleyebilirsiniz. Kayıtların bilgileri maildeki tabloda ve eklerde yer alır; `{{kolon}}` yazılırsa boş kalır ve sayfada uyarı çıkar.
   - Mesajda boş satır yeni paragraf başlatır. **Kayıt tablosu, mesajda `{{tablo}}` yazdığınız yere gelir** (ayrı bir satıra yazın; **Ekle:** düğmesi imlecin olduğu yere ekler). `{{tablo}}` yoksa tablo mesajın altına gelir. Birden çok `{{tablo}}` yazılırsa tablo ilkinin yerine gelir, diğerleri boş kalır. `{{tablo}}` yalnızca mesajda kullanılır, konuda kullanılmaz. Örnek mesaj:
     ```
     Sayın Yetkili,

     Ekte belirtilen yapılara ait ruhsatlar 6 ay sonra pasife geçecektir.

     {{tablo}}

     Bilgilerinize
     ```
   - **Mailde gösterilecek kolonlar**: tablonun 100 kolonu olsa da yalnızca seçtikleriniz, seçtiğiniz sırada ve isterseniz kendi başlığınızla gösterilir. Seçim yoksa tüm kolonlar gösterilir.
   - **Mailde gösterilecek kayıt sayısı** (varsayılan 20): mailin içindeki tabloda en fazla bu kadar kayıt görünür; tamamı eklerdedir. Çok kolonlu tablolarda Gmail sınırı yüzünden daha az kayıt gösterilebilir. Bkz. bölüm 2.
   - Tarihler `GG.AA.YYYY`, tarih-saatler `GG.AA.YYYY SS:DD`, evet/hayır değerleri `Evet/Hayır` olarak yazılır. Ondalıklı sayılar Türkçe biçimde (`2.300,25`) yazılır; tamsayılar (ada, parsel, kimlik no) olduğu gibi kalır.
7. **Dene**:
   - **Eşleşen kayıtları say**: koşulu şu an kaç kaydın sağladığını yeniden sayar (sayı Koşullar bölümünde de kendiliğinden görünür). Hiç kayıt uymuyorsa kaynaktaki toplam kayıt sayısını ve her koşulun tek başına kaç kayda uyduğunu da gösterir; 0 çıkan koşul, kayıtları eleyen koşuldur. Metin karşılaştırmalarında büyük/küçük harf ve Türkçe karakter farkı önemlidir (`Çankaya Belediyesi` ile `ÇANKAYA BELEDİYESİ` aynı değildir); emin değilseniz **içerir** kullanın.
   - **Örnek mail gönder**: maili, koşula şu an uyan gerçek kayıtlarla doldurup yalnızca E-posta sayfasındaki test adresine gönderir; kayıttaki alıcılara ve CC'ye gitmez, Loglar'a yazılmaz. Konu `[Örnek]` ile başlar ve koşula uyan tüm kayıtlar, eklerle birlikte, gerçek maildeki gibi gönderilir. Koşula uyan kayıt yoksa mail `[kolon_adi]` değerleriyle gider ve konuda bu belirtilir. Kaydetmeniz gerekmez.
8. **Kaydet**'e basın. Aktif bir mailde eksik veya hatalı bir alan varsa (geçersiz tarih, alıcı yok, kaynakta olmayan kolon…) kaydedilmez ve hangi mailde neyin eksik olduğu bildirilir: eksiği tamamlayın veya maili pasif yapın. Pasif mailler eksikleriyle kaydedilebilir.

### Gönderim davranışı

- Her mail, gönderildiği anda koşula uyan **tüm** kayıtları içerir. Bir kayıt daha önceki maillerde yer almış olsa da koşula uyduğu sürece her mailde yer alır. Kayıtlar gönderimden hemen önce veritabanından okunur.
- Mail üç durumda gider:
  1. **Yeni kayıt gelince** (açıksa): koşula yeni bir kayıt girdiğinde. Servis her kontrolde koşula uyan kayıtların anahtarlarını önceki kontrolle karşılaştırır; yeni anahtar varsa mail gider. Koşuldan çıkıp sonra yeniden giren kayıt da yeni sayılır. Servis yeniden başlatılınca liste korunur, mail gitmez.
  2. **Zamanlanmış** (açıksa): seçilen gün ve saatte. Servis o saatte kapalıysa açıldığında (en geç 12 saat içinde) gönderilir; aynı saat için iki kez gönderilmez.
  3. **Tanım değişince, hemen**: mail **aktif edildiğinde** veya **veri kaynağı, koşullar, gönderim ayarları ("Mail ne zaman gitsin?" seçimi, kayıtları ayırt eden kolon, gün, saat, "kayıt yoksa da gönder") ya da alıcılar** değişip kaydedildiğinde. Servis değişikliği **Kaydet**'ten birkaç saniye sonra algılar, maili gönderir ve sonra seçili gönderim ayarına göre devam eder. Bu sırada "yeni kayıt gelince" gönderiminin kayıt listesi de yenilenir; aynı değişiklik için ikinci mail gitmez (o sırada veritabanına ulaşılamasa da).
- **Konu, mesaj, mail adı ve maildeki kolonlar** değişince hemen mail gitmez; değişiklik bir sonraki mailde kullanılır. Değişikliği hemen görmek için **Örnek mail gönder**'i kullanın.
- Kaç kaydın gideceği Koşullar bölümünün altında ve Gönderim özetinde yazar; hemen gönderilecekse Gönderim bölümünde sarı uyarı görünür.
- Aynı anda birden çok gönderim sıradaysa (ör. değişiklik ve zamanlanmış saat) tek mail gider.
- Servisi durdurup başlatmak mail göndermez. Pasife alınıp yeniden aktif edilen mail hemen gönderilir.
- Önceki sürümlerden güncellenen mailler bu yapıya kendiliğinden geçer ve güncelleme sırasında mail gönderilmez; önceki sürümden sırada kalan kayıtlar iptal edilir. "Yeni kayıtlar geldikçe" türündeki mailler **Yeni kayıt gelince**, "Zamanlanmış rapor" türündekiler **Belirli gün ve saatte** olur. Güncellemeden sonra Mailler sayfasında her mailin Gönderim bölümünü ("Mail ne zaman gitsin?", gün, saat) kontrol edin.
- Koşulu aynı anda en fazla **100.000** kayıt sağlayabilir. Daha fazlası varsa mail hazırlanmaz; Mailler sayfasında ve log'da hata görünür. Koşulu daraltın.
- Servis bir maili hazırlayamıyorsa (tablo silinmiş, yetki kaldırılmış, kolon adı değişmiş) Mailler sayfasında o mailin üstünde kırmızı bir şeritte nedeni yazar.

## 2. Mailin görünümü: tablo, önizleme, Excel ve PDF

Koşula uyan kayıtlar her zaman **tek bir mailde** gider; kayıt başına ayrı mail gönderilmez. Binlerce kaydı mailin içine koymak hem okunmaz hem de mail şablonunu bozar. Bu yüzden:

- Mail resmi yazışmaya uygun sade bir görünümdedir. Yukarıdan aşağıya:
  1. Üst bilgi: logo (64 piksel yükseklik, oranı korunur), bakanlık, müdürlük, kurum ve uygulama adı; siyah yazıyla, ortalı ve sıkı, böylece Outlook'un önizleme bölmesinde ilk ekranda mesaj da görünür.
  2. Mesaj: Mailler sayfasında yazdığınız metin.
  3. Kayıt tablosu: koyu lacivert başlık satırı, ince gri çizgili sıkı satırlar. Tablo mailin genişliğine yayılır; 4'ten fazla kolon varsa mail daha geniş hazırlanır. Sayı kolonları sağa yaslıdır. Ruhsat no gibi boşluksuz kısa değerler (`YR-2026/00060`) tireden veya eğik çizgiden bölünmez; uzun açıklamalar gerekirse alt satıra geçer. Telefonda tablo kendi kutusunda yana kaydırılır, mailin geri kalanı ekrana sığar.
  4. Alt bilgi: koyu lacivert zemin üzerinde beyaz yazı ("Bu e-posta … tarafından gönderilmektedir").

  Yazı tipi her yerde Arial'dır. Outlook dahil yaygın mail programlarında aynı görünür; boş hücreler satırı yükseltmez.
- Mailin içindeki tabloda en fazla **Mailde gösterilecek kayıt sayısı** (varsayılan 20, en fazla 200) kadar kayıt görünür. Kayıt sayısı bunu aşmıyorsa tamamı tabloda yer alır ve ayrıca bir not yazılmaz.
- Aşıyorsa tablonun hemen altında küçük bir not çıkar:
  > Tabloda 1.250 kaydın ilk 20 tanesi gösterilmektedir. Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır.
- Gmail, gövdesi yaklaşık 100 KB'ı aşan maillerin sonunu kısaltır ("İleti kısaltıldı") ve alt bilgi görünmez. Bunu önlemek için tablo, mail gövdesi 80 KB'ı geçmeyecek kadar kayıt gösterir. Çok kolonlu tablolarda bu, ayarlanan kayıt sayısından az olabilir (ör. 9 kolonda yaklaşık 30 kayıt); not gerçekte gösterilen sayıyı yazar. Bir hücredeki 2.000 harften uzun metin de tabloda kısaltılır, tamamı Excel'dedir.
- **30'dan fazla kolon** varsa (ör. kolon seçmeden çok geniş bir tablo) mailin içinde yalnızca **ilk 12 kolon** gösterilir ve **PDF eklenmez**: bu genişlikte PDF okunmaz, hazırlanması da diğer mailleri bekletir. Kayıtların ve kolonların tamamı Excel'dedir, mailde nedeni yazar. **Mailde gösterilecek kolonlar** bölümünde bunun için sarı bir uyarı çıkar; gerekli kolonları seçerseniz mail ve PDF okunaklı olur.
- Kayıt sayısı ne olursa olsun, tüm kayıtlar iki ek dosya olarak gönderilir:
  - **Excel (.xlsx)**: başlık satırı sabit ve filtreli; tarihler tarih, sayılar sayı olarak yazılır, sıralanabilir. Ondalıklı sayılar binlik ayraçlı ve ondalık haneleriyle görünür (Türkçe Excel'de `2.300,25`) ama sayı olarak kalır. Uzun metinler hücrede alt satıra geçer. İkinci sayfada kurum, liste adı, oluşturulma zamanı ve kayıt sayısı vardır.
  - **PDF**: yatay A4, ilk sayfada logo ve başlık, her sayfada kolon başlıkları ve sayfa numarası. Kolon genişlikleri içeriğe göre ayarlanır: kelimeler harf harf bölünmez, kısa kolonlar içeriğine göre daralır, uzun açıklamalar kalan genişliği kullanır. Ondalıklı sayılar maildeki gibi Türkçe biçimdedir. Okunabilirlik için en fazla **5.000** kayıt içerir; daha fazlasında hem PDF'te hem mailde "tamamı Excel dosyasındadır" yazar.
- Mail, ekler dahil **Azami mail boyutu**'nu (E-posta sayfası, varsayılan 20 MB) geçmez. Önce Excel'e yer ayrılır. PDF sığmazsa eklenmez; Excel de sığmazsa yalnızca ilk kayıtları içerir. Her iki durumda da mailde nedeni yazar.
- Ek dosya adları mailin adından ve zamandan oluşur, ör. `Tahsisi_bitecek_tasinmazlar_raporu_20261210_0830.xlsx`.

## 3. Takip ve sorun giderme

Takibin asıl kaynağı **log dosyasıdır**. Ayar penceresindeki **Loglar** sayfası yalnızca o anki durumun basit bir özetini gösterir.

**Loglar sayfası** (birkaç saniyede bir kendiliğinden yenilenir):

- **Mail durumu**: her mail için servisin son kontrol zamanı, o an koşula uyan kayıt sayısı ve gönderim ayarı (yeni kayıt gelince / gün ve saat). Mail gitmiyorsa önce buraya bakın: koşula uyan 0 kayıt varsa sorun koşuldadır (Mailler sayfasında **Eşleşen kayıtları say**); kayıt varsa "yeni kayıt gelince" gönderiminde mail yalnızca koşula yeni kayıt girince, gün ve saatli gönderimde seçilen gün ve saatte gider; ikisi de kapalıysa yalnızca tanım değişince gider.
- Bir mailin gönderilemeyen gönderimleri varsa aynı bölümde kırmızı şeritte sayısı, **Neden** ve **Ne yapmalı** yazar. **Tekrar gönder** maili yeniden sıraya alır; servis bir sonraki kontrolde koşula o an uyan tüm kayıtlarla gönderir.
- **Son loglar**: log dosyasının son 5 satırı. **Log dosyasını aç** bugünün log dosyasını Not Defteri'nde, **Log klasörü** `logs` klasörünü açar.

**Log dosyası** (`logs\mailsender.YYYY-MM-DD.log`, her gün yeni dosya, 30 gün saklanır) servisin yaptığı her şeyi yazar:

| Ne zaman | Logda yazan |
|---|---|
| Servis başlarken | Sürüm, mail tanımı sayısı ve her mailin özeti (kaynak, koşullar, gönderim ayarı, kayıt yoksa gönderilip gönderilmeyeceği, alıcı sayısı). |
| Ayarları kaydedince | Hangi mailde neyin değiştiği (koşullar için önceki hali), mailin hemen gönderilip gönderilmeyeceği ve güncel tanımı. Değişiklik yoksa "değişiklik yok". |
| Mail aktif edilince veya tanımı değişince | Hemen gönderileceği, gönderim ayarı ve sonraki zamanlanmış gönderim zamanı. |
| Zamanlanmış saat gelince | Gönderimin kuyruğa alındığı. |
| Koşula yeni kayıt girince | Yeni giren kayıtların anahtarları (ilk 20) ve hemen gönderileceği. |
| Koşula uyan kayıt sayısı değişince | Yeni ve önceki sayı (0 ise kaynak ve koşullar). |
| Mail gönderilince | Neden gönderildiği (yeni kayıt bildirimi / zamanlanmış gönderim / tanım değişikliği), kayıt sayısı, alıcılar, konu, ek dosyalar ve boyutları. |
| Kayıt yokken | "koşula uyan kayıt yok, mail gönderilmedi" ("Koşula uyan kayıt yoksa da gönder" kapalıysa). |
| Gönderilemeyince | Hata, ne zaman tekrar deneneceği veya deneme hakkının bittiği. |
| Her 10 dakikada | Her aktif mail için "izleniyor" satırı: kontrol sayısı, koşula şu an uyan kayıt sayısı, gönderim ayarı, sonraki zamanlanmış gönderim. |

Log dosyasında şifre, kayıtların değerleri ve mail metni yer almaz; yalnızca mail konusu, alıcılar, kayıt sayıları ve "yeni kayıt gelince" gönderiminde koşula yeni giren kayıtların anahtarları (ör. `objectid`, en fazla 20) yazılır.
- SMTP sunucusuna ulaşılamazsa mail 1, 2, 4… dakika sonra (en fazla 1 saat arayla) tekrar denenir. **En fazla deneme** sayısına ulaşınca *Gönderilemedi* olur.
- Servis bir mailin gönderimi sırasında kapanırsa o gönderim *Gönderilemedi* olur ve kendiliğinden tekrar gönderilmez; böylece aynı mail iki kez gitmez. Mail ulaşmadıysa Loglar sayfasından tekrar gönderin.
- Ayar penceresindeki hatalar ekranda gösterilir; servisin hataları log dosyasındadır.
- `config.toml` başka bir sunucuya kopyalanırsa şifreler çözülemez. Şifreleri arayüzden yeniden girip kaydedin.
- `config.toml` kilitli olduğu için Not Defteri'yle açmak isterseniz Not Defteri'ni yönetici olarak açın. Ayarları arayüzden değiştirmeniz önerilir.

### Sık karşılaşılan sorunlar

| Belirti | Neden ve çözüm |
|---|---|
| Veritabanı testi başarısız | Hatanın altındaki **Ne yapmalı** kutusuna bakın. Sık nedenler: sunucu adı veya port yanlış, PostgreSQL bu bilgisayardan bağlantı kabul etmiyor (`pg_hba.conf`, hata kodu `28000`) ya da güvenlik duvarı engelliyor. Veritabanı yöneticisinden erişimi kontrol etmesini isteyin. |
| Veritabanı testi: "password authentication failed" veya "sunucu hata kodu 28P01" | Kullanıcı adı veya şifre yanlış. Şifreyi yeniden yazıp **Kaydet**'e basın. |
| Tablo listesinde tablo görünmüyor | Kullanıcının o tabloda SELECT veya şemada USAGE yetkisi yok (bkz. KURULUM bölüm 2). |
| Test maili: "530 … not authenticated" | Sunucu oturum açma istiyor. Kimlik doğrulamayı **Kullanıcı adı ve şifre** yapın. |
| Test maili: "relay access denied" / "550" | Relay bu bilgisayarın IP'sine veya gönderen adresine izin vermiyor. Mail yöneticisinden izin isteyin ya da kullanıcı adı ve şifre ile gönderin. |
| Test maili: sertifika hatası | Kurum içi sunucu kendinden imzalı sertifika kullanıyor. E-posta sayfasında **Sertifika denetimi**'ni kapatın. |
| Test maili başarılı ama mail gelmiyor | Gereksiz/spam klasörüne bakın. Mail yöneticisinden gönderen adresinin engellenmediğini kontrol etmesini isteyin. |
| Mail aktif ama hiç mail gitmiyor | Loglar sayfasının üstündeki **Mail durumu**'na bakın. "koşula uyan 0 kayıt" yazıyorsa koşulu **Eşleşen kayıtları say** ile kontrol edin. Kayıt varsa Mail durumu'ndaki **Gönderim**'e bakın: "Yeni kayıt gelince" seçiliyse mail yalnızca koşula yeni kayıt girince gider (mevcut kayıtların da düzenli gitmesi için "İkisi de"yi seçin); "Belirli gün ve saatte" seçiliyse seçilen gün ve saatte gider. Kalan süre koşulunda tarihi geçmiş kayıtlar dahil değildir. |
| Koşulu veya alıcıları değiştirip kaydettim, mail gelmedi | Log dosyasında kayıt saatinizden birkaç saniye sonra "Mail '…' değişti … Mail hemen gönderilecek" ve "gönderildi" satırları olmalı. "değişiklik yok" yazıyorsa servisin kullandığı tanım aynıdır. "koşula uyan kayıt yok, mail gönderilmedi" yazıyorsa koşulu kontrol edin. Satır hiç yoksa servis çalışmıyordur (Servis sayfası). |
| Konuyu veya mesajı değiştirdim, mail gitmedi | Beklenen davranış: konu, mesaj ve kolon değişiklikleri sonraki mailde kullanılır. Hemen görmek için **Örnek mail gönder**'i kullanın. |
| Kalan süre koşulunda "tarih kolonu değil" hatası | Seçilen kolon metin veya sayı türünde. Kalan süre yalnızca date/timestamp kolonlarında çalışır; tarih metin olarak tutuluyorsa SQL sorgusunda `kolon::date AS kolon_tarih` ile dönüştürüp onu seçin. |
| Servis sayfasında servis durmuş görünüyor | **Başlat**'a basın. Yine duruyorsa `logs` klasöründeki son log dosyasına bakın. |
| Ayarlar başka bilgisayara taşınınca şifreler çalışmıyor | Şifreler yalnızca kaydedildiği bilgisayarda çözülür. Yeni bilgisayarda şifreleri yeniden girip kaydedin. |
