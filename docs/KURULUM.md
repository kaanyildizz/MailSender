# MailSender 1.0 – Kurulum

MailSender, kurumun PostgreSQL veritabanındaki bir tabloyu, view'i veya sizin yazdığınız bir SELECT sorgusunu düzenli olarak kontrol eder. Belirlediğiniz koşulları sağlayan kayıtları tek bir kurum logolu e-postada tablo olarak gönderir; kayıtların tamamını Excel ve PDF olarak ekler.

- **MailSender.exe** tek dosyadır. Çift tıklayınca ayar penceresi açılır; tarayıcı gerekmez.
- Gönderimi arka planda **MailSender** adlı Windows servisi yapar. Servis, kimse oturum açmasa da çalışır.
- Kurumun veritabanına **yalnızca okuma** yapılır. Hiçbir tabloya kayıt eklenmez, hiçbir kayıt değiştirilmez.
- Gönderim kayıtları (ne zaman, hangi mail, kaç kayıt) programın kendi klasöründe tutulur (`veri\mailsender.db`).

Bu sayfa kurulumu anlatır. Mail tanımlama, mailin görünümü ve takip için [KULLANIM.md](KULLANIM.md) sayfasına bakın.

## 0. Gereksinimler

Kuruluma başlamadan önce şunların hazır olduğundan emin olun:

| Gereken | Açıklama |
|---|---|
| Windows | Windows Server 2016 veya üstü ya da Windows 10/11, 64 bit. Başka bir program (.NET, Java, tarayıcı) gerekmez. |
| Yönetici yetkisi | Servisi kurmak ve ayar penceresini açmak için bu bilgisayarda yönetici hesabı. |
| Veritabanına erişim | Bu bilgisayardan PostgreSQL sunucusunun portuna (genelde 5432) erişim. Gerekirse PostgreSQL'in `pg_hba.conf` dosyasına bu bilgisayarın IP'si eklenmelidir (veritabanı yöneticisi yapar). |
| Okuma yetkili kullanıcı | Yalnızca SELECT yetkisi olan bir veritabanı kullanıcısı (bkz. bölüm 2). |
| Mail sunucusu | Kurumun SMTP sunucusu veya relay adresi, portu ve gerekiyorsa kullanıcı adı/şifresi. Relay kullanılacaksa bu bilgisayarın IP'sine ve gönderen adresine izin verilmiş olmalı (mail yöneticisi yapar). |
| Güvenlik duvarı | Bu bilgisayardan veritabanı ve SMTP portlarına giden bağlantılar açık olmalı. MailSender dışarıdan bağlantı kabul etmez; gelen kural gerekmez. |

## 1. Klasör

1. Paketi indirin: GitHub'da deponun **Releases** sayfasını açın (<https://github.com/kaanyildizz/MailSender/releases/latest>) ve **Assets** bölümünde `MailSender-1.0.0.zip` dosyasına tıklayın. ("Source code" dosyaları kaynak koddur, kurulum için gerekmez.)
2. Zip'i sunucuda kalıcı bir klasöre açın. Zip'in içinde `MailSender-1.0.0` klasörü vardır; içindekiler `MailSender.exe`, `docs\` ve `varliklar\` klasörleridir.

Klasör kalıcı bir yerde olmalı (ör. `D:\Uygulamalar\MailSender-1.0.0`). Masaüstü, İndirilenler veya kullanıcı klasörü kullanmayın. Servis exe'yi bu klasörden çalıştırır; kurduktan sonra klasörü taşımayın.

| Dosya / klasör | Açıklama |
|---|---|
| `MailSender.exe` | Program (ayar penceresi + servis) |
| `config.toml` | Ayarlar. İlk kaydedişte oluşur. Şifreler bu bilgisayara özel şifrelenmiş saklanır. |
| `logo.png` / `logo.jpg` | Kurum sayfasından logo seçince buraya kopyalanır |
| `logs\` | Günlük log dosyaları (30 gün saklanır) |
| `veri\mailsender.db` | Gönderim kayıtları |
| `docs\` | Kurulum ve kullanım kılavuzu (`KURULUM.md`, `KULLANIM.md`) |
| `varliklar\yazitipi\LICENSE_DEJAVU.txt` | PDF eklerinde kullanılan DejaVu yazı tipinin lisansı (yazı tipi exe'nin içindedir) |

İnternetten veya e-postayla gelen dosyayı Windows engelleyebilir. Engeli kaldırmak için PowerShell'de (klasör yolunu kendinize göre değiştirin):

```powershell
Get-ChildItem "D:\Uygulamalar\MailSender-1.0.0" -Recurse | Unblock-File
```

Exe ilk açılışta "Windows bilgisayarınızı korudu" uyarısı verirse **Ek bilgi** → **Yine de çalıştır** ile açın.

## 2. Veritabanı kullanıcısı

MailSender'a yalnızca gerekli tablo ve view'lerde okuma (SELECT) yetkisi olan ayrı bir kullanıcı verin. Bu işlemi veritabanı yöneticisi yapar. Örnek:

```sql
CREATE ROLE mailsender_okur LOGIN PASSWORD 'güçlü-bir-şifre';
GRANT CONNECT ON DATABASE veritabani_adi TO mailsender_okur;
GRANT USAGE ON SCHEMA public TO mailsender_okur;
GRANT SELECT ON public.tablo_adi TO mailsender_okur;
-- Sorguda JOIN ile kullanılan her tablo için de SELECT verin:
GRANT SELECT ON public.iller, public.ilceler TO mailsender_okur;
```

Uygulama şu önlemlerle yalnızca okur:

- Her sorgu **salt okunur bir işlem** (`READ ONLY` transaction) içinde çalışır. Sorgu bir şey yazmaya kalksa bile veritabanı reddeder.
- Koşul değerleri sorgunun metnine eklenmez; **parametre** olarak gönderilir. Böylece değerlerle SQL enjeksiyonu yapılamaz.
- Yazdığınız SQL sorgusu çalıştırılmadan önce veritabanına doğrulatılır ve her sorgu en fazla 60 saniye çalışabilir.

Süper kullanıcı (ör. `postgres`) ile bağlanırsanız Veritabanı sayfası bir uyarı gösterir. Çalışır, ancak önerilmez.

## 3. Ayarlar

`MailSender.exe`'ye çift tıklayın. Windows yönetici onayı ister; program servisi yönettiği ve ayar dosyasını kilitlediği için yönetici yetkisi gerekir.

### Kurulum sihirbazı

İlk açılışta (klasörde henüz `config.toml` yokken) **kurulum sihirbazı** açılır ve sizi sırayla şu adımlardan geçirir:

**Hoş geldiniz → Veritabanı → E-posta → Kurum → Servis → Bitti**

- Üstteki adım göstergesi nerede olduğunuzu gösterir; geçtiğiniz adımlara üzerine tıklayarak dönebilirsiniz. Alttaki **Geri** ve **İleri** düğmeleriyle adımlar arasında gezinirsiniz.
- Her adımın üstünde o adımda ne yapacağınız yazar. Veritabanı, E-posta ve Kurum adımları aşağıda anlatılan sayfalarla aynı alanları içerir.
- Zorunlu alanlar boşken **İleri** kapalıdır ve altta hangi alanların gerektiği yazar.
- Veritabanı ve E-posta adımlarında test yapmadan veya test başarısızken **İleri**'ye basarsanız sorulur: **Şimdi test et** veya **Yine de devam et**.
- Test başarısız olursa hatanın altında **Ne yapmalı** kutusu çıkar (ör. şifre yanlış, sunucu bu bilgisayara izin vermiyor, port kapalı, relay izni yok).
- **Servis** adımında **Servisi kur**'a basarak servisi kurarsınız (bkz. bölüm 4). Aynı adımda girdiğiniz ayarların özeti ve hangilerinin test edildiği görünür.
- Ayarlar **Servisi kur**'a bastığınızda ve **Bitti** adımına geçerken kaydedilir.
- **Bitti** adımında **İlk maili oluştur** ile maili adım adım tanımlamaya geçersiniz (bkz. [KULLANIM.md](KULLANIM.md)).

Sihirbazı **Sihirbazı kapat** ile istediğiniz an kapatabilir, daha sonra sol menüdeki **Kurulum sihirbazı** ile yeniden açabilirsiniz. Kaydedilmemiş bilgiler kapatınca kaybolmaz; pencereyi kapatırken kaydetmek isteyip istemediğiniz sorulur.

### Ayar sayfaları

Ayarları sonradan değiştirmek için soldaki menüden sayfalar arasında geçin. Pencere genişken ayar sayfaları iki sütun olur (solda ayarlar, sağda test, önizleme ve bilgi); pencereyi daralttığınızda tek sütuna geçer. **Kurum** sayfasının sağındaki **Mailde görünüm** kartı, girdiğiniz bilgilerin mailin üst ve alt bilgisinde nasıl görüneceğini gösterir. Değişiklikler sağ üstteki **Kaydet** ile kaydedilir. Kaydedilmemiş değişiklik varsa düğmenin yanında turuncu bir uyarı görünür; pencereyi kapatırken de sorulur. Alanların yanındaki **?** işaretinin üzerine gelince açıklama çıkar.

### Veritabanı

Sunucu, port, veritabanı adı, kullanıcı ve şifreyi girin. **Bağlantıyı test et** ile deneyin; başarılıysa kullanıcı adı ve görülebilen tablo/view sayısı yazar. Başarısızsa hata ve altında **Ne yapmalı** açıklaması yazar. Sunucunun Türkçe hata mesajı bozuk karakterlerle gelirse yerine PostgreSQL hata kodu gösterilir (ör. `28P01`: kullanıcı adı veya şifre yanlış, `28000`: `pg_hba.conf` bu bilgisayara izin vermiyor, `3D000`: veritabanı adı yanlış).

### E-posta

- **Sunucu / Port**: kurumun SMTP sunucusu veya relay adresi.
- **Bağlantı güvenliği**: *Şifrelemesiz* (genelde 25, iç ağ relay), *STARTTLS* (genelde 587) veya *SSL/TLS* (genelde 465). Seçince port alışılmış değerine geçer.
- **Sertifika denetimi**: şifreli bağlantıda görünür. Kurum içi sunucu kendinden imzalı sertifika kullanıyorsa ve bağlantı kurulamıyorsa kapatın; bağlantı yine şifreli olur.
- **Kimlik doğrulama**:
  - *İzinli relay*: sunucu bu bilgisayarın IP adresine izin veriyorsa. Kullanıcı adı ve şifre gönderilmez.
  - *Kullanıcı adı ve şifre*: sunucu oturum açma istiyorsa.
- **Gönderen adresi / adı**: maillerin kimden gittiği. Relay'in bu adrese izin vermesi gerekir.
- **Azami mail boyutu (MB)**: ekler dahil bir mailin en büyük boyutu (varsayılan 20). Kurumun mail sunucusunun kabul ettiği sınırdan büyük olmamalı.
- **Test adresi**: kendi adresinizi yazıp **Test maili gönder**'e basın. **Mailler** sayfasındaki **Örnek mail gönder** düğmesi de bu adrese gönderir. Test başarısız olursa hatanın altında **Ne yapmalı** açıklaması yazar.

### Kurum

Bakanlık, müdürlük, kurum ve uygulama adını yazın, **Logo seç** ile logoyu seçin (PNG, JPG, WebP, GIF veya BMP). Logo maile uygun hale getirilip programın klasörüne hemen kaydedilir: biçimi dosya uzantısına değil içeriğine bakılarak anlaşılır, büyük resimler küçültülür, PNG ve JPG dışındaki biçimler PNG'ye çevrilir, telefonla çekilip yan duran (EXIF'te döndürülmüş) fotoğraflar düzeltilir. Bozuk veya yarım kalmış bir resim dosyası kabul edilmez; servis klasördeki logo dosyasını okuyamazsa mailler logosuz gider ve log'a yazılır. (Tarayıcıdan kaydedilen `.png` dosyaları çoğu zaman aslında WebP'dir ve Outlook WebP göstermez; bu dönüşüm sayesinde logo her mail programında görünür.) Logo mailde 64 piksel yüksekliğinde, en-boy oranı korunarak gösterilir; çok geniş logolar en fazla 320 piksel genişliğe sığdırılır. Bu bilgiler mailin üst bilgisinde ve Excel/PDF eklerinde görünür; boş bıraktığınız satır gösterilmez. Sayfanın sağındaki **Mailde görünüm** kartı, mailin üst ve alt bilgisinin bu bilgilerle nasıl görüneceğini yazdıkça gösterir. Her mailin en altında şu yazar:

> Bu e-posta *Uygulama adı* tarafından gönderilmektedir. Lütfen yanıtlamayınız.
> *Bakanlık adı* - *Müdürlük adı*

## 4. Servisi kurma

Sihirbazın **Servis** adımında veya **Servis** sayfasında **Servisi kur**'a basın. Bu düğme:

- Ayarları kaydeder.
- `MailSender` servisini kurar ve başlatır. Servis bilgisayar açılınca kendiliğinden başlar, hata olursa yeniden başlar.
- Servis `NT SERVICE\MailSender` hesabıyla çalışır; ayrı bir kullanıcı veya şifre gerekmez.
- `config.toml`'u yalnızca servisin ve yöneticilerin okuyabileceği şekilde kilitler.

Aynı sayfada:

- **Durum** kartı: **Başlat**, **Durdur** ve **Kaldır** düğmeleri.
- **Çalışma** kartı: **Kontrol aralığı** (veritabanının kaç saniyede bir okunacağı), **Bir turda en fazla mail** ve **En fazla deneme** (geçici hatalarda kaç kez tekrar deneneceği).
- **Dosyalar** kartı: programın klasörü ve onu açan **Klasörü aç** düğmesi.
- **Nasıl çalışır** kartı: kontrol aralığını, kaç mail tanımı olduğunu ve kaçının aktif olduğunu özetler.

Sol alttaki nokta servisin durumunu gösterir (yeşil: çalışıyor, kırmızı: durdu, gri: kurulu değil).

Ayarları sonradan değiştirip **Kaydet**'e bastığınızda servis değişikliği birkaç saniye içinde kendisi algılar. Yeniden başlatmanız gerekmez.

### Kurulum sonrası kontrol

Kurulumun doğru olduğunu şu sırayla kontrol edin:

1. **Veritabanı** sayfasında **Bağlantıyı test et** başarılı.
2. **E-posta** sayfasında **Test maili gönder** ile gelen kutunuza mail ulaştı.
3. **Servis** sayfasında durum **Çalışıyor** ve sol alttaki nokta yeşil.
4. **Mailler** sayfasında bir mail tanımlayıp **Eşleşen kayıtları say** ve **Örnek mail gönder** ile denediniz (bkz. [KULLANIM.md](KULLANIM.md)).
5. Maili aktif edip kaydettiğinizde mail koşula şu an uyan tüm kayıtlarla **hemen bir kez gönderilir**. **Loglar** sayfasının üstündeki **Mail durumu** bölümünde o mail için "Son kontrol" zamanı görünüyor ve **Son loglar**'da "Mail '…' aktif edildi" ve "… gönderildi" satırları var. Bu yüzden maili önce pasifken deneyin; alıcıları doğru girdiğinizden emin olunca aktif edin.

## 5. Güncelleme ve kaldırma

**Yeni sürüme güncelleme:**

1. Yeni paketi, ilk kurulumdaki gibi GitHub'daki **Releases** sayfasından indirip geçici bir klasöre açın.
2. Servis sayfasında **Durdur**'a basın ve ayar penceresini kapatın.
3. Kurulu klasördeki `MailSender.exe`'yi yenisiyle değiştirin; paketteki `docs\` ve `varliklar\` klasörlerini de kopyalayın. `config.toml`, `logo.*`, `logs\` ve `veri\` klasörüne dokunmayın.
4. Exe "kullanımda" hatasıyla değiştirilemiyorsa birkaç saniye bekleyip yeniden deneyin; servis tamamen durana kadar dosya kilitli kalabilir.
5. Ayar penceresini açıp Servis sayfasında **Başlat**'a basın.

Aynı işlem yönetici PowerShell'de şöyle yapılabilir (yolları kendinize göre değiştirin):

```powershell
Stop-Service MailSender
Copy-Item "C:\Temp\MailSender-1.0.0\*" "D:\Uygulamalar\MailSender-1.0.0\" -Recurse -Force
Start-Service MailSender
```

Ayarlar ve gönderim kayıtları korunur. Güncelleme sırasında mail gönderilmez; mailler kendi gönderim ayarlarına göre (yeni kayıt gelince / belirli gün ve saatte) devam eder.

**Kaldırma:** Servis sayfasında **Kaldır**'a basın, sonra klasörü silin.
