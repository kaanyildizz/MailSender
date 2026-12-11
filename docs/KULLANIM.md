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
   - Geçersiz adresler atlanır ve Loglar sayfasında belirtilir.
6. **Mail içeriği**:
   - **Konu** ve **Mesaj**: `{{kayit_sayisi}}` listedeki kayıt sayısıyla, `{{tarih}}` bugünün tarihiyle değiştirilir. Kayıtların bilgileri maildeki tabloda ve eklerde yer alır; `{{kolon}}` yazılırsa boş kalır ve sayfada uyarı çıkar.
   - **Tablonun yeri**: kayıt tablosu mesajda `{{tablo}}` yazdığınız yere gelir. Yazmazsanız ve mesaj en az üç paragrafsa, "Bilgilerinize" veya "Saygılarımızla" gibi kısa son paragraf tablonun altında kalır; aksi halde tablo mesajın sonuna gelir. Örnek:
     ```
     Sayın Yetkili,

     Ekte belirtilen yapılara ait ruhsatlar 6 ay sonra pasife geçecektir.

     Bilgilerinize
     ```
     Bu mesajda tablo ikinci paragrafın altına, "Bilgilerinize" satırının üstüne gelir.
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
- Bir mailin veri kaynağı, koşulları, gönderim türü, anahtar kolonu, rapor günü/saati veya bu seçenek değiştirilirse mail yeniden başlatılır: seçenek kapalıysa koşulu o an sağlayan kayıtlar atlanır, açıksa gönderilir.
- **Bir kayıt, aynı mail tanımında en fazla bir kez listelenir** (rapor hariç). Kayıt koşuldan çıkıp yeniden girse de tekrar listelenmez.
- Daha önce "Her kayıt için ayrı mail" olarak kaydedilmiş mailler otomatik olarak "Yeni kayıtlar geldikçe" türüne çevrilir ve yeniden başlatılır; daha önce mail almış kayıtlar tekrar listelenmez.
- Gönderimden hemen önce kayıtlar yeniden okunur. Artık koşulu sağlamayan kayıt listeden çıkarılır ("İptal").
- Koşulu aynı anda en fazla **100.000** kayıt sağlayabilir. Daha fazlası varsa mail hazırlanmaz; Mailler sayfasında ve log'da hata görünür. Koşulu daraltın.
- Servis bir maili hazırlayamıyorsa (tablo silinmiş, yetki kaldırılmış, kolon adı değişmiş) Mailler sayfasında o mailin üstünde kırmızı bir şeritte nedeni yazar.

## 2. Mailin görünümü: tablo, önizleme, Excel ve PDF

Koşula uyan kayıtlar her zaman **tek bir mailde** gider; kayıt başına ayrı mail gönderilmez. Binlerce kaydı mailin içine koymak hem okunmaz hem de mail şablonunu bozar. Bu yüzden:

- Mail koyu lacivert, turkuaz ve beyaz renklerdedir. Kayıtlar sıkı, kolay okunur bir tabloda gösterilir; tablo içeriği kadar geniştir.
- Mailin içindeki tabloda en fazla **Mailde gösterilecek kayıt sayısı** (varsayılan 20, en fazla 200) kadar kayıt görünür. Kayıt sayısı bunu aşmıyorsa tamamı tabloda yer alır ve ayrıca bir not yazılmaz.
- Aşıyorsa tablonun hemen altında küçük bir not çıkar:
  > Tabloda 1.250 kaydın ilk 20 tanesi gösterilmektedir. Tüm kayıtlar ekteki Excel ve PDF dosyalarındadır.
- Kayıt sayısı ne olursa olsun, tüm kayıtlar **her zaman** iki ek dosya olarak gönderilir:
  - **Excel (.xlsx)**: başlık satırı sabit ve filtreli; tarihler tarih, sayılar sayı olarak yazılır, sıralanabilir. İkinci sayfada kurum, liste adı, oluşturulma zamanı ve kayıt sayısı vardır.
  - **PDF**: yatay A4, ilk sayfada logo ve başlık, her sayfada kolon başlıkları ve sayfa numarası. Okunabilirlik için en fazla **5.000** kayıt içerir; daha fazlasında hem PDF'te hem mailde "tamamı Excel dosyasındadır" yazar.
- Mail, ekler dahil **Azami mail boyutu**'nu (E-posta sayfası, varsayılan 20 MB) geçmez. Önce Excel'e yer ayrılır. PDF sığmazsa eklenmez; Excel de sığmazsa yalnızca ilk kayıtları içerir. Her iki durumda da mailde nedeni yazar.
- Ek dosya adları mailin adından ve zamandan oluşur, ör. `Tahsisi_bitecek_tasinmazlar_raporu_20261210_0830.xlsx`.

## 3. Takip ve sorun giderme

- **Loglar** sayfasının üstündeki **Mail durumu** bölümü, servisin her mail için son kontrol zamanını ve o an koşula uyan kayıt sayısını gösterir. Mail gitmiyorsa önce buraya bakın: koşula uyan 0 kayıt varsa sorun koşuldadır (Mailler sayfasında **Eşleşen kayıtları say**); kayıt varsa ama mail gitmiyorsa, mail açıldığında var olan kayıtlar atlanmıştır (**Koşula şu an uyan kayıtlara da gönder** seçeneğine bakın).
- **Loglar** sayfası son 300 gönderimi gösterir. Üstteki düğmelerle *Gönderilemeyen / İptal*, *Bekleyen* veya *Gönderilen* kayıtları süzebilirsiniz.
- Gönderilemeyen ve iptal edilen her kaydın altında **Neden** (servisin gördüğü sorun, rapor için kaynak ve koşullar) ve **Ne yapmalı** yazar. **Log dosyaları** düğmesi `logs` klasörünü açar.

  | Durum | Anlamı |
  |---|---|
  | Bekliyor | Sırada. Geçici bir hatadan sonra bekliyorsa nedeni altında yazar. |
  | Gönderiliyor | Şu an gönderiliyor. |
  | Gönderildi | Gönderildi. |
  | Gönderilemedi | Gönderilemedi; neden altında kırmızı yazar. |
  | İptal | Gönderim anında kayıt koşulu artık sağlamıyordu. |
  | Atlandı | Mail ilk açıldığında zaten koşulu sağlıyordu ("Atlananları da göster" ile görünür). |

- **Tekrar gönder**: *Gönderilemedi* veya *İptal* durumundaki kaydı yeniden sıraya alır.
- SMTP sunucusuna ulaşılamazsa mail 1, 2, 4… dakika sonra (en fazla 1 saat arayla) tekrar denenir. **En fazla deneme** sayısına ulaşınca *Gönderilemedi* olur.
- Servis bir mailin gönderimi sırasında kapanırsa o kayıt *Gönderilemedi* olur ve kendiliğinden tekrar gönderilmez; böylece aynı mail iki kez gitmez. Mail ulaşmadıysa Loglar sayfasından tekrar gönderin.
- Servisin ayrıntılı logu `logs\mailsender.*.log` dosyalarındadır. Loglarda şifre ve mail içeriği yer almaz. Ayar penceresindeki hatalar ekranda gösterilir.
- `config.toml` başka bir sunucuya kopyalanırsa şifreler çözülemez. Şifreleri arayüzden yeniden girip kaydedin.
- `config.toml` kilitli olduğu için Not Defteri'yle açmak isterseniz Not Defteri'ni yönetici olarak açın. Ayarları arayüzden değiştirmeniz önerilir.
