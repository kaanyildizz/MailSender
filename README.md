# MailSender

MailSender, PostgreSQL veritabanındaki bir tabloyu, view'i veya bir SELECT sorgusunu düzenli olarak kontrol eder. Belirlediğiniz koşula uyan kayıtları **tek bir kurumsal e-postada tablo olarak** gönderir ve kayıtların tamamını **Excel ve PDF** olarak ekler.

- Tek dosya: `MailSender.exe`. Çift tıklayınca ayar penceresi açılır; tarayıcı gerekmez.
- Gönderimi arka planda **MailSender** Windows servisi yapar.
- Veritabanına **yalnızca okuma** yapılır; kurumun hiçbir tablosuna kayıt eklenmez veya değiştirilmez.
- Kayıt başına ayrı mail gönderilmez: eşleşen tüm kayıtlar tek mailde gider.

![Mailler sayfası](docs/ekran/mailler.png)

## Hızlı başlangıç

1. [Releases](../../releases) sayfasından `MailSender-1.0.0.zip` dosyasını indirin ve sunucuda kalıcı bir klasöre açın.
2. Veritabanı yöneticisinden yalnızca SELECT yetkisi olan bir kullanıcı isteyin ([KURULUM.md – Veritabanı kullanıcısı](docs/KURULUM.md#2-veritabanı-kullanıcısı)).
3. `MailSender.exe`'yi çalıştırın (yönetici onayı ister). **Veritabanı**, **E-posta** ve **Kurum** sayfalarını doldurup **Kaydet**'e basın.
4. **Mailler** sayfasında **Yeni mail** ile tabloyu, koşulları, alıcıları ve mail içeriğini girin. **Eşleşen kayıtları say** ve **Örnek mail gönder** ile deneyin.
5. **Servis** sayfasında **Servisi kur**'a basın.

Ayrıntılar:

- [Kurulum](docs/KURULUM.md): klasör, veritabanı kullanıcısı, ayarlar, servis, güncelleme ve kaldırma.
- [Kullanım](docs/KULLANIM.md): mail tanımlama, mailin görünümü (önizleme, Excel, PDF), takip ve sorun giderme.

## Mail nasıl görünür

Mailin içindeki tabloda en fazla **Mailde gösterilecek kayıt sayısı** kadar kayıt yer alır (varsayılan 20, en fazla 200). Kayıt daha fazlaysa tablonun altında "Tabloda N kaydın ilk 20 tanesi gösterilmektedir." notu çıkar. Kayıtların tamamı her zaman Excel ve PDF ekindedir. Tablo, mesajda `{{tablo}}` yazdığınız yere (yazmazsanız "Bilgilerinize" gibi kapanış satırının üstüne) gelir. Mail, ekler dahil E-posta sayfasındaki boyut sınırını (varsayılan 20 MB) geçmez.

![Örnek mail](docs/ekran/ornek_mail.png)

İki gönderim türü vardır:

- **Yeni kayıtlar geldikçe**: her kontrolde koşula yeni giren kayıtlar tek mailde gider. Bir kayıt yalnızca bir kez listelenir. İsterseniz koşula şu an uyan kayıtlar da ilk mailde gönderilir.
- **Zamanlanmış rapor**: seçilen gün ve saatte koşula o an uyan tüm kayıtlar tek mailde gider.

## Takip

**Loglar** sayfası her mailin son kontrolünü, koşula uyan kayıt sayısını, gönderilemeyen maillerin nedenini ve ne yapılması gerektiğini gösterir.

![Loglar sayfası](docs/ekran/loglar.png)

Ayar sayfaları geniş pencerede iki sütun (solda ayarlar, sağda test ve önizleme), dar pencerede tek sütun olur.

| Kurum | E-posta | Servis |
|---|---|---|
| ![Kurum](docs/ekran/kurum.png) | ![E-posta](docs/ekran/eposta.png) | ![Servis](docs/ekran/servis.png) |

## Güvenlik

- Her sorgu salt okunur bir işlem (`READ ONLY` transaction) içinde çalışır.
- Koşul değerleri sorguya parametre olarak gönderilir; SQL enjeksiyonu yapılamaz. Kolon ve tablo adları veritabanından doğrulanır.
- Şifreler `config.toml` içinde bu bilgisayara özel (Windows DPAPI) şifrelenir; servis kurulunca dosya yalnızca servis ve yöneticiler tarafından okunabilir.
- Loglarda şifre ve mail içeriği yer almaz.
- Gönderim kayıtları programın kendi klasöründeki SQLite dosyasında (`veri\mailsender.db`) tutulur.

## Kaynaktan derleme

Gerekenler: Windows, [Rust](https://rustup.rs) (MSVC araç zinciri).

```powershell
cargo build --release
```

Çıktı: `target\release\MailSender.exe`. Exe yönetici yetkisi isteyen bir manifest ile derlenir. Testler yönetici yetkisi olmadan çalışsın diye testlerde bu ortam değişkeni kullanılır:

```powershell
$env:MAILSENDER_YONETICISIZ = "1"; cargo test
```

Paket içeriği: `MailSender.exe`, `docs\KURULUM.md`, `docs\KULLANIM.md`, `varliklar\yazitipi\LICENSE_DEJAVU.txt`.

## Lisans

PDF eklerinde kullanılan DejaVu yazı tipinin lisansı `varliklar/yazitipi/LICENSE_DEJAVU.txt` dosyasındadır. Projenin kendi lisansı henüz belirlenmemiştir.
