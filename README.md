# MailSender

MailSender, PostgreSQL veritabanındaki bir tabloyu, view'i veya bir SELECT sorgusunu düzenli olarak kontrol eder. Belirlediğiniz koşula uyan kayıtları **tek bir kurumsal e-postada tablo olarak** gönderir ve kayıtların tamamını **Excel ve PDF** olarak ekler.

- Tek dosya: `MailSender.exe`. Çift tıklayınca ayar penceresi açılır; tarayıcı gerekmez.
- Gönderimi arka planda **MailSender** Windows servisi yapar.
- Veritabanına **yalnızca okuma** yapılır; kurumun hiçbir tablosuna kayıt eklenmez veya değiştirilmez.
- Kayıt başına ayrı mail gönderilmez: eşleşen tüm kayıtlar tek mailde gider.

## İndirme

Kurulum paketi bu deponun **[`indir`](indir)** klasöründedir: **[indir/MailSender-1.0.0.zip](indir/MailSender-1.0.0.zip)**

1. Yukarıdaki bağlantıya tıklayın.
2. Açılan sayfanın sağ üstündeki indirme düğmesine (**Download raw file**, aşağı ok simgesi) basın.

Paketin içinde `MailSender.exe`, kurulum ve kullanım kılavuzları (`docs\KURULUM.md`, `docs\KULLANIM.md`) ve yazı tipi lisansı vardır. `indir` klasöründeki paket her zaman en güncel sürümdür; GitHub'daki Releases sayfasına bakmanız gerekmez.

## Hızlı başlangıç

1. `MailSender-1.0.0.zip` dosyasını indirin (bkz. İndirme) ve sunucuda kalıcı bir klasöre açın (ör. `D:\Uygulamalar\MailSender-1.0.0`).
2. Veritabanı yöneticisinden yalnızca SELECT yetkisi olan bir kullanıcı isteyin ([KURULUM.md – Veritabanı kullanıcısı](docs/KURULUM.md#2-veritabanı-kullanıcısı)).
3. `MailSender.exe`'yi çalıştırın (yönetici onayı ister). **Veritabanı**, **E-posta** ve **Kurum** sayfalarını doldurup **Kaydet**'e basın.
4. **Mailler** sayfasında **Yeni mail** ile tabloyu, koşulları, alıcıları ve mail içeriğini girin. **Eşleşen kayıtları say** ve **Örnek mail gönder** ile deneyin.
5. **Servis** sayfasında **Servisi kur**'a basın.

Ayrıntılar:

- [Kurulum](docs/KURULUM.md): gereksinimler, klasör, veritabanı kullanıcısı, ayarlar, servis, kurulum sonrası kontrol, güncelleme ve kaldırma.
- [Kullanım](docs/KULLANIM.md): mail tanımlama, mailin görünümü (tablo, Excel, PDF), takip, sık karşılaşılan sorunlar.

## Mail nasıl görünür

Mailin içindeki tabloda en fazla **Mailde gösterilecek kayıt sayısı** kadar kayıt yer alır (varsayılan 20, en fazla 200). Kayıt daha fazlaysa tablonun altında "Tabloda N kaydın ilk 20 tanesi gösterilmektedir." notu çıkar. Kayıtların tamamı her zaman Excel ve PDF ekindedir. Tablo, mesajda `{{tablo}}` yazdığınız yere gelir; yazmazsanız mesajın altına gelir. Mail, ekler dahil E-posta sayfasındaki boyut sınırını (varsayılan 20 MB) geçmez.

Mail resmi yazışmaya uygun sade bir görünümdedir: üst bilgi (logo, bakanlık, müdürlük, kurum, uygulama adı) siyah yazıyla, tablo başlığı ve alt bilgi koyu lacivert, gerisi beyazdır. Yazı tipi Arial'dır; tablo mailin genişliğine yayılır.

Her mail, gönderildiği anda koşula uyan **tüm** kayıtları içerir (daha önceki maillerde yer almış olsalar da). Her mailde iki gönderim ayrı ayrı açılabilir:

- **Anlık**: servis veritabanını sürekli dinler; koşula yeni bir kayıt girdiği anda mail gider.
- **Zamanlanmış**: seçilen gün ve saatte (ör. her gün 08:00) mail gider.

Ayrıca mail aktif edildiğinde veya veri kaynağı, koşullar, gönderim ayarları ya da alıcılar değişip kaydedildiğinde hemen bir kez gider. Konu, mesaj ve kolon değişiklikleri hemen gönderim yapmaz; sonraki mailde kullanılır.

Koşullar sabit değerlerle (ör. `durum = 'ONAY'`) ve **kalan süre** ile kurulabilir: bir tarih kolonunun bugünden itibaren N gün/hafta/ay/yıl içinde dolduğu kayıtlar (ör. "bitiş tarihine 1 aydan az kalan ruhsatlar"). Süre her gün yeniden hesaplanır; ikisi birlikte kullanılabilir.

## Takip

Asıl kayıt **log dosyasıdır** (`logs\mailsender.YYYY-MM-DD.log`, 30 gün): ayar değişiklikleri (hangi mailde ne değişti), mailin hemen veya zamanında gönderilmek üzere kuyruğa alınması, koşula uyan kayıt sayısındaki değişimler, gönderilen mailler (alıcı, kayıt sayısı, ekler), hatalar ve her mail için 10 dakikada bir "izleniyor" satırı.

Ayar penceresindeki **Loglar** sayfası anlık bir özettir: her mailin son kontrolü ve koşula uyan kayıt sayısı, gönderilemeyen mailler (nedeni, ne yapılmalı, **Tekrar gönder**) ve log dosyasının son 5 satırı.

Ayar penceresi boyutlandırılabilir: ayar sayfaları geniş pencerede iki sütun (solda ayarlar, sağda test, önizleme ve bilgi), dar pencerede tek sütun olur; Loglar sayfası pencerenin genişliğini kullanır.

## Güvenlik

- Her sorgu salt okunur bir işlem (`READ ONLY` transaction) içinde çalışır.
- Koşul değerleri sorguya parametre olarak gönderilir; SQL enjeksiyonu yapılamaz. Kolon ve tablo adları veritabanından doğrulanır.
- Şifreler `config.toml` içinde bu bilgisayara özel (Windows DPAPI) şifrelenir; servis kurulunca dosya yalnızca servis ve yöneticiler tarafından okunabilir.
- Loglarda şifre, kayıtların değerleri ve mail metni yer almaz; yalnızca mail konusu, alıcılar ve kayıt anahtarları yazılır.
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

Paket içeriği: `MailSender.exe`, `docs\KURULUM.md`, `docs\KULLANIM.md`, `varliklar\yazitipi\LICENSE_DEJAVU.txt`. Yeni sürüm hazırlanınca bu dosyalar `MailSender-1.0.0` adlı bir klasörde zip'lenir ve `indir\` klasöründeki paketin yerine konur.

## Lisans

PDF eklerinde kullanılan DejaVu yazı tipinin lisansı `varliklar/yazitipi/LICENSE_DEJAVU.txt` dosyasındadır. Projenin kendi lisansı henüz belirlenmemiştir.
