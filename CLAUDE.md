# MailSender (genel ürün): Claude için proje notları

Herhangi bir kurumda kullanılacak **genel** ürün. PostgreSQL'deki bir tablo,
view veya SELECT sorgusunda koşula uyan kayıtları tek bir kurumsal mailde tablo
olarak gönderir, kayıtların tamamını Excel ve PDF olarak ekler. Tek exe:
çift tıklanınca yerel pencere (yönetim arayüzü), `--servis` ile Windows servisi.

- Kullanıcıya yönelik belgeler: `README.md`, `docs/KURULUM.md`, `docs/KULLANIM.md`. Davranış değişince bunları da güncelle.
- Sürüm **1.0.0'da kalır** (ürün henüz yayınlanmadı; kullanıcı ara sürüm numarasını reddetti).
- MERBİS'e özel eski uygulama **ayrı projedir**: `C:\ClaudeMD\MERBIS\MailSender` (GitHub `kaanyildizz/MerbisMailSender`, özel). Ona dokunma, bu repoya kod taşıma.

## Ürün kararları (kullanıcının, değiştirme)

- Arayüz yerel pencere (iced 0.14, tiny-skia). **Tarayıcı arayüzü yasak.**
- Tüm adlar genel: exe, servis ve iş adı `MailSender`. Kuruma özel ad yok.
- Kullanıcıya görünen metinlerde "kural" değil **"mail"** ("Mailler" sayfası, "Yeni mail", "Mail adı"). Koddaki adlar `kural` kalır. Geçmiş sayfasının adı "Loglar".
- Kurum veritabanı **yalnızca okunur**. Gönderim durumu exe dizinindeki yerel SQLite'ta (`veri\mailsender.db`).
- Alıcılar yalnızca sabit Kime ve CC adresleri.
- Ayarlar exe yanındaki `config.toml`'da. Şifreler Windows DPAPI (makine kapsamı) ile şifreli; arayüz açılışta çözer.
- Mail alt bilgisi sabit: "Bu e-posta <uygulama adı> tarafından gönderilmektedir. Lütfen yanıtlamayınız." ve altında "<bakanlık> - <müdürlük>".

## Gönderim modeli

- Her mail, gönderim anında koşula uyan **tüm** kayıtları içerir. Kayıt başına takip yok, "bir kez gönderildi" yok (kullanıcı reddetti). Gövdede önizleme (`onizleme_sayisi`, en fazla 200), tamamı XLSX ve PDF ekinde.
- Mail başına iki ayrı seçenek, ikisi birlikte açılabilir:
  - **Anlık** (`anlik_gonder` + `anahtar_kolon`): servis sürekli dinler. Koşula yeni anahtar girince mail hemen gider. Koşuldan çıkan kayıt ve servisin yeniden başlaması mail göndermez. Anahtar listesi SQLite `anlik_anahtar` / `anlik_taban` tablolarında.
  - **Zamanlanmış** (`zamanli_gonder` + `rapor_gunleri` + `rapor_saati`): seçilen gün ve saatte. Servis o saatte kapalıysa 12 saat içinde gönderilir.
- **Tanım değişince hemen bir kez** gönderilir: mail aktif edilince veya kaynak, koşullar, gönderim ayarları ya da alıcılar değişince (`Kural::tanim_imzasi`, `IMZA_ONEKI = "v3"`). Konu, mesaj ve kolon değişikliği göndermez.
- Aynı anda birden çok olay sıradaysa tek mail gider.
- Koşula uyan kayıt yoksa mail gitmez, `bos_rapor_gonder` açıksa gider.
- Sürüm geçişi **mail göndermez**: eski imza (önek farklı) sessizce benimsenir, eski kuyruk iptal edilir.
- Koşullar AND ile bağlanır. "kalan süre" koşulu (`Islem::KalanSure`): tarih kolonu bugün ile bugün + N gün/hafta/ay/yıl arasında. Geçmiş ve boş tarihler hariç. Yalnızca date/timestamp kolonlarında.
- Arayüzde işlemler kolon türüne göre listelenir (`KolonTuru`; tarihte "bu tarihten sonra/önce"). Tarih arayüzde GG.AA.YYYY yazılır ama config'te **YYYY-AA-GG** saklanır (`tarih_iso`): hem imza değişmez hem PostgreSQL gün/ay karıştırmaz. Gönderim arayüzde tek soru (`GonderimZamani`), config'te yine `anlik_gonder` + `zamanli_gonder`. Kayıt sayısı koşul değişince 700 ms sonra kendiliğinden sayılır (`sayimi_planla`, `sayim_nesli`).
- Logo içeriğinden tanınır ve her zaman baştan sona çözülür (bozuk/yarım dosya reddedilir, mail logosuz gider). Sıradan 8 bit PNG/JPEG olduğu gibi kalır; WebP vb. (Outlook göstermez), büyük, 16 bit, CMYK veya EXIF'te döndürülmüş resim PNG'ye çevrilir (`mail::logoyu_hazirla`): seçilirken ve servis gönderirken. 12.000 px kenar / 40 MP üstü çözülmeden reddedilir.
- Arayüz kayıtlı `Kosul.deger`'i kendiliğinden **asla** yeniden yazmaz (imza değişir, mail gider). Eski ayardaki yıl-ay-gün değerleri (`2025-1-1`, `2025-01-01 00:00:00`) geçerli sayılır; noktalı kayıtlı değer için yalnızca uyarı gösterilir. Tarih kutusu yazılanı `Durum::tarih_yazi`'da tutar (`tarih_kutusu`).
- Üstteki Kaydet, aktif bir mailde kayıtlı halinde olmayan yeni bir eksik varsa kaydetmez (`kayit_engeli`); eski ayardan gelen eksikler engellemez.
- Tanım değişince veya sürüm geçişinde anlık anahtar listesi aynı turda silinir (`motor::tanimi_isle`); o turda veritabanı okunamasa da sonraki tur fazladan mail göndermez.
- Loglarda ve Loglar sayfasında gönderim ayarı arayüzdeki adlarla yazılır (`motor::gonderim_metni`: "yeni kayıt gelince"); `Kural::gonderim_ozeti` artık yalnızca testlerde.
- Mesajda `{{kayit_sayisi}}`, `{{tarih}}` ve `{{tablo}}` (tablonun yeri; yoksa mesajın altı). Konuda yalnızca ilk ikisi.
- Mail gövdesi en fazla `GOVDE_AZAMI_BAYT` (80 KB): Gmail ~102 KB'ta keser; tablo sığdığı kadar kayıt gösterir. 30'dan çok kolonda (`GENIS_TABLO_KOLON`) gövdede ilk 12 kolon (`GENIS_GORUNEN_KOLON`) gösterilir, PDF hiç üretilmez (294 kolonda 3 dk sürüp kuyruğu bekletiyordu); tamamı Excel'de. 2.000 harften uzun hücre gövdede kısaltılır. Ondalıklar (`Bicim::Ondalik`) mailde/PDF'te `2.300,25`; hiç ondalık kısmı olmayan numeric kolon tamsayı sayılır. Logo 64 px, width+height birlikte (Outlook).
- Eski ayar anahtarları (`gonderim`, `bekleme_sn`, `mevcutlara_gonder`, ...) okunur ama yazılmaz.

## Kod haritası

| Dosya | Görev |
|---|---|
| `src/main.rs` | Giriş: pencere, `--servis`, `--on-planda` (konsolda servis döngüsü, testlerde kullanılır) |
| `src/motor.rs` | Servis döngüsü: imza/zamanlama (`zamanla`), anlık tespit (`kontrol_et`), kuyruk gönderimi (`kuyrugu_gonder`), loglar |
| `src/vt.rs` | PostgreSQL okuma: `planla` (kaynak + koşullar, parametreli SQL), `eslesenler`, `eslesen_anahtarlar`, `sayi` |
| `src/kayit.rs` | Yerel SQLite: `gonderim`, `kural_baslangic` (imza), anlık anahtarlar |
| `src/yapilandirma.rs` | `config.toml` modeli (`Kural`, `Kosul`, `Islem`, `SureBirimi`), imza ve özet metinleri, eski ayar dönüşümü |
| `src/sablon.rs` | Mail HTML/düz metin, `{{tablo}}` yerleşimi, kaçışlama |
| `src/ek.rs` | XLSX (rust_xlsxwriter) ve PDF (krilla) ekleri |
| `src/mail.rs` | SMTP (lettre) |
| `src/sifreleme.rs` | DPAPI ile şifre saklama |
| `src/servis.rs` | Windows servis kur/kaldır/başlat/durdur |
| `src/arayuz/` | iced arayüzü: `sihirbaz.rs` (kurulum sihirbazı; `config.toml` yokken açılır, menüden yeniden açılır), `kurallar.rs` (Mailler sayfası; yeni mail adım adım, kayıtlı mail tek sayfa), `ayarlar.rs` (Veritabanı, E-posta, Kurum), `izleme.rs` (Servis, Loglar), `tema.rs`, `bilesen.rs` |
| `build.rs` | İkon ve manifest gömer; `MAILSENDER_YONETICISIZ=1` yoksa `requireAdministrator` |

## Güvenlik kuralları (kesin)

- Kurum DB'sine yalnızca SELECT; tüm SQL parametreli, kolon adları DB'den doğrulanıp tırnaklanır. SQL injection'a açık hiçbir yol olmamalı.
- Kurumun kullanıcı tablosu üzerinden asla işlem yapılmaz.
- Şifreler sohbette istenmez, loglara yazılmaz. Loglarda kayıt değerleri ve mail gövdesi olmaz (anlık gönderimde yalnızca yeni anahtarlar, en fazla 20).
- Gerçek kurum relay'ini asla test etme. Testler 127.0.0.1'de yerel SMTP yakalayıcı ve yerel PostgreSQL ile.
- DB değişiklikleri kullanıcıya SQL olarak verilir; canlı veya kurum DB'sinde sen çalıştırma.
- Yalnızca kendi başlattığın süreçleri durdur (PID veya görev kimliğiyle).

## Derleme ve test

- Testler ve hata ayıklama derlemesi yönetici istemesin diye: `MAILSENDER_YONETICISIZ=1 cargo test` / `cargo build`.
- Sürüm derlemesi bu değişken **olmadan**: `cargo build --release`; ardından exe'de `requireAdministrator` geçtiğini kontrol et.
- Arayüz ekran görüntüsü testi: `MS_GORUNTU_AYAR=<config.toml> MS_GORUNTU_CIKTI=<klasör> MS_GORUNTU_SAYFALAR=1 MS_GORUNTU_KURALLAR=zzz cargo test goruntu -- --ignored`. `MS_GORUNTU_SIHIRBAZ=1` sihirbaz ve yeni mail adımlarını da çeker (logo önizlemesi için `logo.png`'yi `target\debug\deps`'e koy).
- Örnek mail/Excel/PDF (veritabanısız): `MS_ORNEK_CIKTI=<klasör> [MS_ORNEK_LOGO=<png>] cargo test ornek_dosyalar -- --ignored`. Outlook görünümü için HTML'i Word COM ile PDF'e çevir (`PageSetup.PageWidth=820`); telefon için Edge headless ile 375 px iframe.
- Uçtan uca: exe'yi `--on-planda` ile geçici bir dizinde, yerel PostgreSQL (ör. port 55432) ve yerel SMTP yakalayıcıyla çalıştır; gelen `.eml` dosyalarını kontrol et.

## Her değişikliğin sonu (kullanıcı istemeden yapılır)

Tek klasör: `dist\MailSender-1.0.0` hem paketin içeriği hem de kullanıcının bilgisayarında servisin çalıştığı kurulumdur. Ayrı bir "canli" klasörü ve güncelleme betiği **yoktur** (kullanıcı kaldırttı).

1. Commit (Türkçe mesaj) ve `git -c credential.helper=manager push origin main`.
2. `dist\MailSender-1.0.0`'ı güncelle:
   - Çalışan exe üzerine yazılamaz ama yeniden adlandırılabilir: `MailSender.exe` → `MailSender.eski.exe` (varsa eskisini önce sil), sonra yeni `target\release\MailSender.exe`'yi koy.
   - `docs\KURULUM.md`, `docs\KULLANIM.md`, `varliklar\yazitipi\LICENSE_DEJAVU.txt` dosyalarını aynı alt klasörlere kopyala.
3. Zip'i **yalnızca paket dosyalarından** üret (exe, `docs\`, `varliklar\`); `config.toml`, `logs\`, `veri\`, `logo.*`, `*.eski.exe` asla zip'e girmez. Klasör adı zip içinde `MailSender-1.0.0\` olsun. Zip'i `dist\MailSender-1.0.0.zip` olarak koy ve GitHub Release `v1.0.0`'a yükle: `gh release upload v1.0.0 dist\MailSender-1.0.0.zip --clobber -R kaanyildizz/MailSender`. Belgeler kurumları Releases sayfasına yönlendirir; repoda zip/indir klasörü **yoktur**. Gönderim davranışı değiştiyse Release notunu da güncelle (`gh release edit v1.0.0 --notes-file ...`).
4. Servisi yeniden başlat (tek Windows onayı):
   `Start-Process powershell.exe -Verb RunAs -ArgumentList '-NoProfile','-Command','Restart-Service MailSender'`
   Açık bir MailSender penceresi eski exe ile çalışmaya devam eder; kullanıcıya kapatıp yeniden açmasını söyle.
5. Doğrula: çalışan servis sürecinin exe'si `dist\MailSender-1.0.0\MailSender.exe`, özeti yeni exe ile aynı, servis RUNNING, log'da beklenen satırlar.

## Kullanıcının kurulumu (kendi bilgisayarı)

- `dist\MailSender-1.0.0`: servis (`NT SERVICE\MailSender`) buradan çalışır; kullanıcı testlerini de buradaki son sürümle yapar. `config.toml` ACL ile kilitli, okunamaz. Loglar (`logs\`) ve `veri\mailsender.db` okunabilir; DB'yi yalnızca salt okunur aç (`file:...?mode=ro`).
- `dist\MailSender-1.0.0` klasörünü silme veya yeniden oluşturma; içindeki çalışma dosyaları (ayarlar, gönderim kayıtları, loglar) kullanıcının.
- Claude yönetici değil; yükseltilmiş adımları kullanıcı onaylar.
