# MailSender 1.0 – Kurulum

MailSender, kurumun PostgreSQL veritabanındaki bir tabloyu, view'i veya sizin yazdığınız bir SELECT sorgusunu düzenli olarak kontrol eder. Belirlediğiniz koşulları sağlayan kayıtlar için kurum logolu e-posta gönderir.

- **MailSender.exe** tek dosyadır. Çift tıklayınca ayar penceresi açılır; tarayıcı gerekmez.
- Gönderimi arka planda **MailSender** adlı Windows servisi yapar. Servis, kimse oturum açmasa da çalışır.
- Kurumun veritabanına **yalnızca okuma** yapılır. Hiçbir tabloya kayıt eklenmez, hiçbir kayıt değiştirilmez.
- Hangi kayıt için mail gittiği programın kendi klasöründe tutulur (`veri\mailsender.db`).

Bu sayfa kurulumu anlatır. Mail tanımlama, mailin görünümü ve takip için [KULLANIM.md](KULLANIM.md) sayfasına bakın.

## 1. Klasör

Klasörü sunucuda kalıcı bir yere kopyalayın (ör. `D:\Uygulamalar\MailSender-1.0.0`). Servis exe'yi bu klasörden çalıştırır; kurduktan sonra klasörü taşımayın.

| Dosya / klasör | Açıklama |
|---|---|
| `MailSender.exe` | Program (ayar penceresi + servis) |
| `config.toml` | Ayarlar. İlk kaydedişte oluşur. Şifreler bu bilgisayara özel şifrelenmiş saklanır. |
| `logo.png` / `logo.jpg` | Kurum sayfasından logo seçince buraya kopyalanır |
| `logs\` | Günlük log dosyaları (30 gün saklanır) |
| `veri\mailsender.db` | Gönderim kayıtları |
| `LICENSE_DEJAVU.txt` | PDF eklerinde kullanılan DejaVu yazı tipinin lisansı (yazı tipi exe'nin içindedir) |

İnternetten veya e-postayla gelen dosyayı Windows engelleyebilir. Engeli kaldırmak için PowerShell'de (klasör yolunu kendinize göre değiştirin):

```powershell
Get-ChildItem "D:\Uygulamalar\MailSender-1.0.0" -Recurse | Unblock-File
```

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

Soldaki menüden sayfalar arasında geçin. Pencere genişken ayar sayfaları iki sütun olur (solda ayarlar, sağda test, önizleme ve bilgi); pencereyi daralttığınızda tek sütuna geçer. **Kurum** sayfasının sağındaki **Mailde görünüm** kartı, girdiğiniz bilgilerin mailin üst ve alt bilgisinde nasıl görüneceğini gösterir. Değişiklikler sağ üstteki **Kaydet** ile kaydedilir. Kaydedilmemiş değişiklik varsa düğmenin yanında turuncu bir uyarı görünür; pencereyi kapatırken de sorulur. Alanların yanındaki **?** işaretinin üzerine gelince açıklama çıkar.

### Veritabanı

Sunucu, port, veritabanı adı, kullanıcı ve şifreyi girin. **Bağlantıyı test et** ile deneyin; başarılıysa kullanıcı adı ve görülebilen tablo/view sayısı yazar.

### E-posta

- **Sunucu / Port**: kurumun SMTP sunucusu veya relay adresi.
- **Bağlantı güvenliği**: *Şifrelemesiz* (genelde 25, iç ağ relay), *STARTTLS* (genelde 587) veya *SSL/TLS* (genelde 465). Seçince port alışılmış değerine geçer.
- **Sertifika denetimi**: şifreli bağlantıda görünür. Kurum içi sunucu kendinden imzalı sertifika kullanıyorsa ve bağlantı kurulamıyorsa kapatın; bağlantı yine şifreli olur.
- **Kimlik doğrulama**:
  - *İzinli relay*: sunucu bu bilgisayarın IP adresine izin veriyorsa. Kullanıcı adı ve şifre gönderilmez.
  - *Kullanıcı adı ve şifre*: sunucu oturum açma istiyorsa.
- **Gönderen adresi / adı**: maillerin kimden gittiği. Relay'in bu adrese izin vermesi gerekir.
- **Azami mail boyutu (MB)**: ekler dahil bir mailin en büyük boyutu (varsayılan 20). Kurumun mail sunucusunun kabul ettiği sınırdan büyük olmamalı.
- **Test adresi**: kendi adresinizi yazıp **Test maili gönder**'e basın. **Mailler** sayfasındaki **Örnek mail gönder** düğmesi de bu adrese gönderir.

### Kurum

Bakanlık, müdürlük, kurum ve uygulama adını yazın, **Logo seç** ile logoyu seçin (PNG veya JPG, en fazla 2 MB). Seçilen dosya programın klasörüne hemen kopyalanır. Bu bilgiler mailin üst bilgisinde ve Excel/PDF eklerinde görünür. Her mailin en altında şu yazar:

> Bu e-posta *Uygulama adı* tarafından gönderilmektedir. Lütfen yanıtlamayınız.
> *Bakanlık adı* - *Müdürlük adı*

## 4. Servisi kurma

**Servis** sayfasında **Servisi kur**'a basın. Bu düğme:

- Ayarları kaydeder.
- `MailSender` servisini kurar ve başlatır. Servis bilgisayar açılınca kendiliğinden başlar, hata olursa yeniden başlar.
- Servis `NT SERVICE\MailSender` hesabıyla çalışır; ayrı bir kullanıcı veya şifre gerekmez.
- `config.toml`'u yalnızca servisin ve yöneticilerin okuyabileceği şekilde kilitler.

Aynı sayfada **Başlat**, **Durdur** ve **Kaldır** düğmeleri; **Kontrol aralığı**, **Bir turda en fazla mail** ve **En fazla deneme** ayarları ve programın klasörünü açan **Klasörü aç** düğmesi vardır. Sol alttaki nokta servisin durumunu gösterir (yeşil: çalışıyor, kırmızı: durdu, gri: kurulu değil).

Ayarları sonradan değiştirip **Kaydet**'e bastığınızda servis değişikliği birkaç saniye içinde kendisi algılar. Yeniden başlatmanız gerekmez.

## 5. Güncelleme ve kaldırma

**Yeni sürüme güncelleme:**

1. Servis sayfasında **Durdur**'a basın.
2. Ayar penceresini kapatın.
3. `MailSender.exe`'yi yenisiyle değiştirin; paketteki `KURULUM.md`, `KULLANIM.md` ve `LICENSE_DEJAVU.txt` dosyalarını da klasöre kopyalayın.
4. Ayar penceresini açıp **Başlat**'a basın.

Ayarlar ve gönderim kayıtları korunur. Daha önce mail almış kayıtlara ikinci mail gitmez.

**Kaldırma:** Servis sayfasında **Kaldır**'a basın, sonra klasörü silin.
