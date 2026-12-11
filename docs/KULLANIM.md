# MailSender 1.0 – Kullanım

Bu sayfa mail tanımlamayı, mailin görünümünü ve takibi anlatır. Kurulum için [KURULUM.md](KURULUM.md) sayfasına bakın.

## 1. Mail oluşturma

Mail içerikleri **Mailler** sayfasında oluşturulur. **Yeni mail**'e basın. Sağdaki düzenleyici yukarıdan aşağıya şu bölümlerden oluşur. Eksik bir şey varsa düzenleyicinin üstünde "Tamamlanması gerekenler" şeridi görünür.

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
3. **Koşullar**: kolon, işlem ve değer. Koşulların **hepsi** sağlanmalıdır. Daha karmaşık mantık gerekiyorsa SQL sorgusunun `WHERE` kısmına yazın.
4. **Gönderim**: her mail, koşula uyan kayıtları **tek bir mailde tablo olarak** gönderir; kayıtların tamamı ayrıca **Excel ve PDF** olarak eklenir. Kayıt başına ayrı mail gönderilmez. İki tür vardır:
   - **Yeni kayıtlar geldikçe**: her kontrolde koşulu yeni sağlayan kayıtlar tek bir mailde listelenir. **Anahtar kolon** (her kaydı tekil tanımlayan kolon, genellikle `objectid` veya `id`) gerekir; bir kayıt yalnızca bir kez listelenir. **Bekleme süresi**: kayıt bu süre boyunca değişmeden koşulu sağlarsa listeye girer; kayıt birkaç adımda dolduruluyorsa 30–60 sn verin.
   - **Zamanlanmış rapor**: seçtiğiniz gün ve saatte, koşulu o an sağlayan **tüm** kayıtların listesi gider. **Koşula uyan kayıt yoksa da gönder** işaretliyse boş rapor da gönderilir.
5. **Alıcılar**:
   - **Kime** ve **Bilgi (CC)**: mailin gideceği adresler, virgülle ayrılır.
   - Geçersiz adresler atlanır ve log dosyasında belirtilir.
6. **Mail içeriği**:
   - **Konu** ve **Mesaj**: `{{kayit_sayisi}}` listedeki kayıt sayısıyla, `{{tarih}}` bugünün tarihiyle değiştirilir. Bunları elle yazabilir veya mesajın altındaki **Ekle:** düğmeleriyle ekleyebilirsiniz. Kayıtların bilgileri maildeki tabloda ve eklerde yer alır; `{{kolon}}` yazılırsa boş kalır ve sayfada uyarı çıkar.
   - Mesajda boş satır yeni paragraf başlatır. **Kayıt tablosu mesajın altına gelir.** Örnek mesaj:
     ```
     Sayın Yetkili,

     Ekte belirtilen yapılara ait ruhsatlar 6 ay sonra pasife geçecektir.

     Bilgilerinize
     ```
   - **Mailde gösterilecek kolonlar**: tablonun 100 kolonu olsa da yalnızca seçtikleriniz, seçtiğiniz sırada ve isterseniz kendi başlığınızla gösterilir. Seçim yoksa tüm kolonlar gösterilir.
   - **Mailde gösterilecek kayıt sayısı** (varsayılan 20): mailin içindeki tabloda en fazla bu kadar kayıt görünür; tamamı eklerdedir. Bkz. bölüm 2.
   - Tarihler `GG.AA.YYYY`, tarih-saatler `GG.AA.YYYY SS:DD`, evet/hayır değerleri `Evet/Hayır` olarak yazılır.
7. **Dene**:
   - **Eşleşen kayıtları say**: koşulu şu an kaç kaydın sağladığını gösterir. Hiç kayıt uymuyorsa kaynaktaki toplam kayıt sayısını ve her koşulun tek başına kaç kayda uyduğunu da gösterir; 0 çıkan koşul, kayıtları eleyen koşuldur. Metin karşılaştırmalarında büyük/küçük harf ve Türkçe karakter farkı önemlidir (`Çankaya Belediyesi` ile `ÇANKAYA BELEDİYESİ` aynı değildir); emin değilseniz **içerir** kullanın.
   - **Örnek mail gönder**: maili, koşula şu an uyan gerçek kayıtlarla doldurup yalnızca E-posta sayfasındaki test adresine gönderir; kayıttaki alıcılara ve CC'ye gitmez, Loglar'a yazılmaz. Konu `[Örnek]` ile başlar ve koşula uyan tüm kayıtlar, eklerle birlikte, gerçek maildeki gibi gönderilir. Koşula uyan kayıt yoksa mail `[kolon_adi]` değerleriyle gider ve konuda bu belirtilir. Kaydetmeniz gerekmez.
8. **Kaydet**'e basın.

### Gönderim davranışı

- Varsayılan olarak, "Yeni kayıtlar geldikçe" türünde bir mail ilk kez aktif olduğunda o an koşulu **zaten sağlayan kayıtlar listelenmez**. Bu kayıtlar "Atlandı" olarak not edilir. Mail yalnızca bundan sonra koşulu sağlayan kayıtları listeler.
- Tablodaki mevcut kayıtlara da mail gitmesi isteniyorsa Gönderim bölümünde **Koşula şu an uyan kayıtlara da gönder** işaretlenir. Kaydedildiğinde koşulu şu an sağlayan ve daha önce listelenmemiş kayıtların (daha önce "Atlandı" olanlar dahil) tamamı ilk kontrolde tek bir mailde gönderilir. İşaretlemeden önce **Eşleşen kayıtları say** ile kaç kayıt olduğunu kontrol edin. Bu seçenek zamanlanmış raporda yoktur; rapor zaten o an koşula uyan tüm kayıtları listeler.
- Bir mailin veri kaynağı, koşulları, gönderim türü, anahtar kolonu, rapor günü/saati veya bu seçenek değiştirilirse mail yeniden başlatılır: seçenek kapalıysa koşulu o an sağlayan kayıtlar atlanır, açıksa daha önce gönderilmemiş olanlar gönderilir. Servis değişikliği **Kaydet**'ten birkaç saniye sonra algılar ve log dosyasına hangi mailde neyin değiştiğini, mailin yeniden başlatılıp başlatılmadığını ve koşula o an uyan kaç kaydın kuyruğa alındığını, atlandığını veya daha önce gönderildiği için tekrar gönderilmeyeceğini yazar.
- Konu, mesaj, alıcılar veya maildeki kolonlar değişirse mail yeniden başlatılmaz; değişiklik bir sonraki mailde kullanılır.
- **Bir kayıt, aynı mail tanımında en fazla bir kez gönderilir** (rapor hariç). Gönderilmiş kayıt koşuldan çıkıp yeniden girse de tekrar gönderilmez.
- İstisna: hiç gönderilmeden "İptal" olan kayıt (gönderim anında koşulu sağlamıyordu) koşula yeniden uyarsa yeniden listelenir ve gönderilir. Böylece koşulu daraltıp sonra genişlettiğinizde, arada iptal olan kayıtlar kaybolmaz.
- Daha önce "Her kayıt için ayrı mail" olarak kaydedilmiş mailler otomatik olarak "Yeni kayıtlar geldikçe" türüne çevrilir ve yeniden başlatılır; daha önce mail almış kayıtlar tekrar listelenmez.
- Gönderimden hemen önce kayıtlar yeniden okunur. Artık koşulu sağlamayan kayıt listeden çıkarılır ("İptal").
- Koşulu aynı anda en fazla **100.000** kayıt sağlayabilir. Daha fazlası varsa mail hazırlanmaz; Mailler sayfasında ve log'da hata görünür. Koşulu daraltın.
- Servis bir maili hazırlayamıyorsa (tablo silinmiş, yetki kaldırılmış, kolon adı değişmiş) Mailler sayfasında o mailin üstünde kırmızı bir şeritte nedeni yazar.

## 2. Mailin görünümü: tablo, önizleme, Excel ve PDF

Koşula uyan kayıtlar her zaman **tek bir mailde** gider; kayıt başına ayrı mail gönderilmez. Binlerce kaydı mailin içine koymak hem okunmaz hem de mail şablonunu bozar. Bu yüzden:

- Mail resmi yazışmaya uygun sade bir görünümdedir. Yukarıdan aşağıya:
  1. Üst bilgi: logo, bakanlık, müdürlük, kurum ve uygulama adı; siyah yazıyla, ortalı.
  2. Mesaj: Mailler sayfasında yazdığınız metin.
  3. Kayıt tablosu: koyu lacivert başlık satırı, ince gri çizgili sıkı satırlar. Tablo mailin genişliğine yayılır; 4'ten fazla kolon varsa mail daha geniş hazırlanır.
  
  Yazı tipi her yerde Arial'dır. Outlook dahil yaygın mail programlarında aynı görünür; boş hücreler satırı yükseltmez.
  4. Alt bilgi: koyu lacivert zemin üzerinde beyaz yazı ("Bu e-posta … tarafından gönderilmektedir").
- Mailin içindeki tabloda en fazla **Mailde gösterilecek kayıt sayısı** (varsayılan 20, en fazla 200) kadar kayıt görünür. Kayıt sayısı bunu aşmıyorsa tamamı tabloda yer alır ve ayrıca bir not yazılmaz.
- Aşıyorsa tablonun hemen altında küçük bir not çıkar:
  > Tabloda 1.250 kaydın ilk 20 tanesi gösterilmektedir. Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır.
- Kayıt sayısı ne olursa olsun, tüm kayıtlar **her zaman** iki ek dosya olarak gönderilir:
  - **Excel (.xlsx)**: başlık satırı sabit ve filtreli; tarihler tarih, sayılar sayı olarak yazılır, sıralanabilir. İkinci sayfada kurum, liste adı, oluşturulma zamanı ve kayıt sayısı vardır.
  - **PDF**: yatay A4, ilk sayfada logo ve başlık, her sayfada kolon başlıkları ve sayfa numarası. Okunabilirlik için en fazla **5.000** kayıt içerir; daha fazlasında hem PDF'te hem mailde "tamamı Excel dosyasındadır" yazar.
- Mail, ekler dahil **Azami mail boyutu**'nu (E-posta sayfası, varsayılan 20 MB) geçmez. Önce Excel'e yer ayrılır. PDF sığmazsa eklenmez; Excel de sığmazsa yalnızca ilk kayıtları içerir. Her iki durumda da mailde nedeni yazar.
- Ek dosya adları mailin adından ve zamandan oluşur, ör. `Tahsisi_bitecek_tasinmazlar_raporu_20261210_0830.xlsx`.

## 3. Takip ve sorun giderme

Takibin asıl kaynağı **log dosyasıdır**. Ayar penceresindeki **Loglar** sayfası yalnızca anlık, basit bir özet gösterir.

**Loglar sayfası** (birkaç saniyede bir kendiliğinden yenilenir):

- **Mail durumu**: her mail için servisin son kontrol zamanı ve o an koşula uyan kayıt sayısı. Mail gitmiyorsa önce buraya bakın: koşula uyan 0 kayıt varsa sorun koşuldadır (Mailler sayfasında **Eşleşen kayıtları say**); kayıt varsa ama mail gitmiyorsa, bu kayıtlar daha önce gönderilmiş veya mail açıldığında atlanmıştır (log dosyasında "başlatıldı" satırına ve **Koşula şu an uyan kayıtlara da gönder** seçeneğine bakın).
- Bir mailin gönderilemeyen kayıtları varsa aynı bölümde kırmızı şeritte sayısı, **Neden** ve **Ne yapmalı** yazar. **Tekrar gönder** bu kayıtları yeniden sıraya alır; servis bir sonraki kontrolde tek mailde gönderir.
- **Son loglar**: log dosyasının son 5 satırı. **Log dosyasını aç** bugünün log dosyasını Not Defteri'nde, **Log klasörü** `logs` klasörünü açar.

**Log dosyası** (`logs\mailsender.YYYY-MM-DD.log`, her gün yeni dosya, 30 gün saklanır) servisin yaptığı her şeyi yazar:

| Ne zaman | Logda yazan |
|---|---|
| Servis başlarken | Sürüm, mail tanımı sayısı ve her mailin özeti (kaynak, koşullar, tür, anahtar kolon, mevcut kayıtlara gönder, alıcı sayısı). |
| Ayarları kaydedince | Hangi mailde neyin değiştiği (koşullar için önceki hali), mailin yeniden başlatılıp başlatılmayacağı ve güncel tanımı. Değişiklik yoksa "değişiklik yok". |
| Mail (yeniden) başlatılınca | Koşulu o an sağlayan kayıt sayısı; kaçının kuyruğa alındığı, kaçının atlandığı, kaçının daha önce gönderildiği için tekrar gönderilmeyeceği. |
| Koşula uyan kayıt sayısı değişince | Yeni ve önceki sayı (0 ise kaynak ve koşullar). |
| Yeni kayıt koşula girince | Kuyruğa alınan kayıtların anahtarları (ilk 20). |
| Mail gönderilince | Kayıt sayısı, alıcılar, konu, ek dosyalar ve boyutları, kayıt anahtarları (ilk 20). |
| Gönderilemeyince | Hata, ne zaman tekrar deneneceği veya deneme hakkının bittiği. |
| Her 10 dakikada | Her aktif mail için "izleniyor" satırı: kontrol sayısı, koşula uyan kayıt sayısı, yeni kayıt olup olmadığı. |

Log dosyasında şifre, kayıtların değerleri ve mail metni yer almaz; yalnızca mail konusu, alıcılar ve kayıt anahtarları (ör. `objectid`) yazılır.
- SMTP sunucusuna ulaşılamazsa mail 1, 2, 4… dakika sonra (en fazla 1 saat arayla) tekrar denenir. **En fazla deneme** sayısına ulaşınca *Gönderilemedi* olur.
- Servis bir mailin gönderimi sırasında kapanırsa o kayıt *Gönderilemedi* olur ve kendiliğinden tekrar gönderilmez; böylece aynı mail iki kez gitmez. Mail ulaşmadıysa Loglar sayfasından tekrar gönderin.
- Ayar penceresindeki hatalar ekranda gösterilir; servisin hataları log dosyasındadır.
- `config.toml` başka bir sunucuya kopyalanırsa şifreler çözülemez. Şifreleri arayüzden yeniden girip kaydedin.
- `config.toml` kilitli olduğu için Not Defteri'yle açmak isterseniz Not Defteri'ni yönetici olarak açın. Ayarları arayüzden değiştirmeniz önerilir.

### Sık karşılaşılan sorunlar

| Belirti | Neden ve çözüm |
|---|---|
| Veritabanı testi: "Hedef makine etkin olarak reddetti" / bağlantı zaman aşımı | Sunucu adı veya port yanlış, PostgreSQL bu bilgisayardan bağlantı kabul etmiyor ya da güvenlik duvarı engelliyor. Veritabanı yöneticisinden `pg_hba.conf` ve port erişimini kontrol etmesini isteyin. |
| Veritabanı testi: "password authentication failed" | Kullanıcı adı veya şifre yanlış. Şifreyi yeniden yazıp **Kaydet**'e basın. |
| Tablo listesinde tablo görünmüyor | Kullanıcının o tabloda SELECT veya şemada USAGE yetkisi yok (bkz. KURULUM bölüm 2). |
| Test maili: "530 … not authenticated" | Sunucu oturum açma istiyor. Kimlik doğrulamayı **Kullanıcı adı ve şifre** yapın. |
| Test maili: "relay access denied" / "550" | Relay bu bilgisayarın IP'sine veya gönderen adresine izin vermiyor. Mail yöneticisinden izin isteyin ya da kullanıcı adı ve şifre ile gönderin. |
| Test maili: sertifika hatası | Kurum içi sunucu kendinden imzalı sertifika kullanıyor. E-posta sayfasında **Sertifika denetimi**'ni kapatın. |
| Test maili başarılı ama mail gelmiyor | Gereksiz/spam klasörüne bakın. Mail yöneticisinden gönderen adresinin engellenmediğini kontrol etmesini isteyin. |
| Mail aktif ama hiç mail gitmiyor | Loglar sayfasının üstündeki **Mail durumu**'na bakın. "koşula uyan 0 kayıt" yazıyorsa koşulu **Eşleşen kayıtları say** ile kontrol edin. Kayıt varsa **Log dosyasını aç** ile son "başlatıldı" satırına bakın: kayıtlar atlandıysa **Koşula şu an uyan kayıtlara da gönder** seçeneğini kullanın; "daha önce listelendiği için tekrar gönderilmeyecek" yazıyorsa bu kayıtlar bu mailde zaten gönderilmiştir. |
| Koşulu değiştirip kaydettim, bir şey olmadı | Log dosyasında kayıt saatinizden birkaç saniye sonra "Mail '…' değişti" satırı olmalı. "değişiklik yok" yazıyorsa servisin kullandığı koşul aynıdır. Satır hiç yoksa servis çalışmıyordur (Servis sayfası). |
| Servis sayfasında servis durmuş görünüyor | **Başlat**'a basın. Yine duruyorsa `logs` klasöründeki son log dosyasına bakın. |
| Ayarlar başka bilgisayara taşınınca şifreler çalışmıyor | Şifreler yalnızca kaydedildiği bilgisayarda çözülür. Yeni bilgisayarda şifreleri yeniden girip kaydedin. |
