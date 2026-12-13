//! Kurallar sayfası: soldaki kural listesi ve seçili kuralın düzenleyicisi.

use iced::{
    Alignment::Center,
    Length::{Fill, Shrink},
    Task,
    widget::{button, checkbox, column, combo_box, container, pick_list, row, scrollable, text, text_editor, text_input, toggler},
};

use super::{
    Mesaj, Uygulama, Yukleme,
    bilesen::{self, Oge, alan, etiket, kart},
    ikon,
    tema::{self, KALIN, MONO, Tur},
};
use crate::{
    vt::Kolon,
    yapilandirma::{Islem, KaynakTuru, Kosul, Kural, MailKolonu, SURE_AZAMI, SureBirimi, adresleri_bol, saat_coz},
};

const GUNLER: [(u8, &str); 7] = [(1, "Pzt"), (2, "Sal"), (3, "Çar"), (4, "Per"), (5, "Cum"), (6, "Cmt"), (7, "Paz")];

/// Seçili kuralın düzenleyici durumu.
#[derive(Default)]
pub struct Durum {
    pub secili: Option<usize>,
    sorgu: text_editor::Content,
    govde: text_editor::Content,
    kolon_ara: String,
    pub(super) sayi: Option<Yukleme<crate::vt::Sayim>>,
    ornek: Option<Yukleme<usize>>,
}

impl Durum {
    pub fn sec(&mut self, yap: &crate::yapilandirma::Yapilandirma, i: usize) {
        let Some(k) = yap.kurallar.get(i) else {
            self.secili = None;
            return;
        };
        self.secili = Some(i);
        self.sorgu = text_editor::Content::with_text(&k.sorgu);
        self.govde = text_editor::Content::with_text(&k.govde);
        self.kolon_ara.clear();
        self.sayi = None;
        self.ornek = None;
    }
}

#[derive(Debug, Clone)]
pub enum KuralMesaji {
    Sec(usize),
    Yeni,
    SilOnayi,
    Sil,
    Ad(String),
    Aktif(bool),
    Kaynak(KaynakTuru),
    Tablo(super::TabloSecenegi),
    TablolariYenile,
    Sorgu(text_editor::Action),
    SorguyuDogrula,
    KosulEkle,
    KosulKolon(usize, String),
    KosulIslem(usize, Islem),
    KosulDeger(usize, String),
    KosulBirim(usize, SureBirimi),
    KosulSil(usize),
    Anlik(bool),
    Anahtar(String),
    Zamanli(bool),
    Gun(u8),
    Saat(String),
    BosRapor(bool),
    Kime(String),
    Bilgi(String),
    Konu(String),
    Govde(text_editor::Action),
    AlanEkle(String),
    KolonSec(String, bool),
    KolonBaslik(String, String),
    KolonTasi(String, bool),
    KolonAra(String),
    Onizleme(String),
    Say,
    SayiGeldi(Result<crate::vt::Sayim, String>),
    OrnekGonder,
    OrnekGeldi(Result<usize, String>),
}

/// Kaydetmeden önce kullanıcıya gösterilen eksikler.
pub fn sorunlar(k: &Kural) -> Vec<String> {
    let mut v = Vec::new();
    match k.kaynak {
        KaynakTuru::Tablo if k.tablo.trim().is_empty() => v.push("Tablo seçilmedi".to_string()),
        KaynakTuru::Sorgu if k.sorgu.trim().is_empty() => v.push("SQL sorgusu boş".to_string()),
        _ => {}
    }
    if k.anlik_gonder && k.anahtar_kolon.trim().is_empty() {
        v.push("Anlık gönderim için anahtar kolon seçilmedi".into());
    }
    if k.zamanli_gonder {
        if k.rapor_gunleri.is_empty() {
            v.push("Zamanlanmış gönderim için gün seçilmedi".into());
        }
        if saat_coz(&k.rapor_saati).is_none() {
            v.push("Gönderim saati SS:DD biçiminde olmalı (ör. 08:30)".into());
        }
    }
    if adresleri_bol(&k.sabit_alicilar).is_empty() && adresleri_bol(&k.bilgi_alicilar).is_empty() {
        v.push("Alıcı yok".into());
    }
    for a in adresleri_bol(&k.sabit_alicilar).iter().chain(adresleri_bol(&k.bilgi_alicilar).iter()) {
        if crate::mail::adres(a).is_err() {
            v.push(format!("Geçersiz adres: {a}"));
        }
    }
    if k.konu.trim().is_empty() {
        v.push("Konu boş".into());
    }
    if k.onizleme_sayisi == 0 {
        v.push("Mailde gösterilecek kayıt sayısı en az 1 olmalı".into());
    }
    for (i, x) in k.kosullar.iter().enumerate() {
        if x.kolon.is_empty() {
            v.push(format!("{}. koşulda kolon seçilmedi", i + 1));
        }
        if x.islem == Islem::KalanSure && x.sure().is_none() {
            v.push(format!("{}. koşulda kalan süre 1 ile {SURE_AZAMI} arasında bir sayı olmalı", i + 1));
        }
    }
    v
}

fn gonderim_kisa(k: &Kural) -> String {
    let mut v = Vec::new();
    if k.anlik_gonder {
        v.push("Anlık".to_string());
    }
    if k.zamanli_gonder {
        let ozet = k.zamanlama_ozeti();
        let mut c = ozet.chars();
        v.push(c.next().map(|b| b.to_uppercase().chain(c).collect()).unwrap_or(ozet));
    }
    if v.is_empty() {
        return "Yalnızca değişince".into();
    }
    v.join(" + ")
}

impl Uygulama {
    fn secili_kural(&self) -> Option<&Kural> {
        self.kural.secili.and_then(|i| self.yap.kurallar.get(i))
    }

    fn secili_kural_mut(&mut self) -> Option<&mut Kural> {
        self.kural.secili.and_then(|i| self.yap.kurallar.get_mut(i))
    }

    /// Kaynağın (tablo veya sorgu) imzası; kolonlar bu imzaya göre önbelleklenir.
    pub(super) fn kaynak_imzasi(&self, k: &Kural) -> String {
        let kaynak = match k.kaynak {
            KaynakTuru::Tablo => format!("t\u{1f}{}\u{1f}{}", k.sema, k.tablo),
            KaynakTuru::Sorgu => format!("s\u{1f}{}", k.sorgu.trim()),
        };
        format!("{}\u{1e}{kaynak}", self.vt_imzasi())
    }

    fn kaynak_durumu(&self, k: &Kural) -> Option<&Yukleme<(Vec<Kolon>, Option<String>)>> {
        self.kaynaklar.get(&self.kaynak_imzasi(k))
    }

    /// Seçili kuralın bilinen kolonları (son başarılı okuma).
    fn kolonlar(&self, k: &Kural) -> &[Kolon] {
        match self.kaynak_durumu(k) {
            Some(Yukleme::Hazir((v, _))) => v,
            _ => self.son_kolonlar.get(&k.id).map(Vec::as_slice).unwrap_or(&[]),
        }
    }

    /// Seçili kuralın kaynağının kolonlarını (henüz okunmadıysa) okur.
    /// `zorla`: hata almış olsa da yeniden dene.
    pub(super) fn kaynagi_yukle(&mut self, zorla: bool) -> Task<Mesaj> {
        let Some(k) = self.secili_kural().cloned() else { return Task::none() };
        let bos = match k.kaynak {
            KaynakTuru::Tablo => k.tablo.trim().is_empty(),
            KaynakTuru::Sorgu => k.sorgu.trim().is_empty(),
        };
        if bos || !self.vt_ayarli() {
            return Task::none();
        }
        let imza = self.kaynak_imzasi(&k);
        match self.kaynaklar.get(&imza) {
            Some(Yukleme::Hazir(_) | Yukleme::Yukleniyor) => return Task::none(),
            Some(Yukleme::Hata(_)) if !zorla => return Task::none(),
            _ => {}
        }
        self.kaynaklar.insert(imza.clone(), Yukleme::Yukleniyor);
        let yap = self.yap.clone();
        let id = k.id.clone();
        Task::perform(
            async move { crate::motor::kaynak_bilgisi(&yap, &k).await.map_err(|e| format!("{e:#}")) },
            move |r| Mesaj::KaynakGeldi(imza.clone(), id.clone(), r),
        )
    }

    pub(super) fn kural_guncelle(&mut self, m: KuralMesaji) -> Task<Mesaj> {
        use KuralMesaji as M;
        match m {
            M::Sec(i) => return self.kural_sec(i),
            M::Yeni => {
                let mut k = Kural::default();
                let n = self.yap.kurallar.len() + 1;
                k.ad = format!("Yeni mail {n}");
                self.yap.kurallar.push(k);
                return self.kural_sec(self.yap.kurallar.len() - 1);
            }
            M::SilOnayi => {
                if let Some(k) = self.secili_kural() {
                    self.onay = Some(super::Onay {
                        baslik: "Mail silinsin mi?".into(),
                        metin: format!(
                            "\"{}\" silinecek. Kaydettiğinizde servis bu mailin gönderimini bırakır; sıradaki gönderimleri iptal edilir.",
                            k.ad
                        ),
                        eylemler: vec![("Maili sil".into(), Mesaj::Kural(M::Sil), true)],
                    });
                }
            }
            M::Sil => {
                self.onay = None;
                if let Some(i) = self.kural.secili {
                    self.yap.kurallar.remove(i);
                    if self.yap.kurallar.is_empty() {
                        self.kural.secili = None;
                    } else {
                        return self.kural_sec(i.min(self.yap.kurallar.len() - 1));
                    }
                }
            }
            M::TablolariYenile => {
                self.tablolar = None;
                return self.tablolari_yukle();
            }
            M::SorguyuDogrula => return self.kaynagi_yukle(true),
            M::Sorgu(a) => {
                let duzenleme = a.is_edit();
                self.kural.sorgu.perform(a);
                if duzenleme {
                    let metin = self.kural.sorgu.text();
                    if let Some(k) = self.secili_kural_mut() {
                        k.sorgu = metin;
                    }
                }
            }
            M::Govde(a) => {
                let duzenleme = a.is_edit();
                self.kural.govde.perform(a);
                if duzenleme {
                    let metin = self.kural.govde.text();
                    if let Some(k) = self.secili_kural_mut() {
                        k.govde = metin;
                    }
                }
            }
            M::AlanEkle(ad) => {
                self.kural
                    .govde
                    .perform(text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(format!("{{{{{ad}}}}}")))));
                let metin = self.kural.govde.text();
                if let Some(k) = self.secili_kural_mut() {
                    k.govde = metin;
                }
            }
            M::KolonAra(s) => self.kural.kolon_ara = s,
            M::Say => {
                let Some(k) = self.secili_kural().cloned() else { return Task::none() };
                self.kural.sayi = Some(Yukleme::Yukleniyor);
                let yap = self.yap.clone();
                return Task::perform(
                    async move { crate::motor::eslesen_sayisi(&yap, &k).await.map_err(|e| format!("{e:#}")) },
                    |r| Mesaj::Kural(M::SayiGeldi(r)),
                );
            }
            M::SayiGeldi(r) => {
                self.kural.sayi = Some(match r {
                    Ok(n) => Yukleme::Hazir(n),
                    Err(e) => Yukleme::Hata(e),
                })
            }
            M::OrnekGonder => {
                let Some(k) = self.secili_kural().cloned() else { return Task::none() };
                let alici = self.yap.smtp.test_alicisi.trim().to_string();
                if alici.is_empty() {
                    self.bildir(Tur::Uyari, "Önce E-posta sayfasında test maillerinin gideceği adresi girin.");
                    return Task::none();
                }
                self.kural.ornek = Some(Yukleme::Yukleniyor);
                let yap = self.yap.clone();
                return Task::perform(
                    async move { crate::motor::ornek_gonder(&yap, &k, &alici).await.map_err(|e| format!("{e:#}")) },
                    |r| Mesaj::Kural(M::OrnekGeldi(r)),
                );
            }
            M::OrnekGeldi(r) => match r {
                Ok(n) => {
                    self.kural.ornek = Some(Yukleme::Hazir(n));
                    let a = self.yap.smtp.test_alicisi.trim().to_string();
                    if n == 0 {
                        self.bildir(
                            Tur::Uyari,
                            format!("Koşula uyan kayıt bulunamadı; mail kolon adlarıyla ([kolon]) örnek olarak {a} adresine gönderildi. \"Eşleşen kayıtları say\" ile hangi koşulun kayıtları elediğini görün."),
                        );
                    } else {
                        let ne = if n == 1 { "ilk kaydın bilgileriyle".to_string() } else { format!("koşula uyan {n} kayıtla") };
                        self.bildir(Tur::Basari, format!("Örnek mail, {ne} {a} adresine gönderildi."));
                    }
                }
                Err(e) => {
                    self.kural.ornek = Some(Yukleme::Hata(e.clone()));
                    self.bildir(Tur::Hata, e);
                }
            },
            alan_mesaji => {
                let kaynak_degisti = matches!(alan_mesaji, M::Kaynak(_) | M::Tablo(_));
                let Some(k) = self.secili_kural_mut() else { return Task::none() };
                kurali_duzenle(k, alan_mesaji);
                self.kural.sayi = None;
                if kaynak_degisti {
                    return self.kaynagi_yukle(false);
                }
            }
        }
        Task::none()
    }

    pub(super) fn kurallar_sayfasi(&self) -> Oge<'_, Mesaj> {
        let liste = self.kural_listesi();
        let duzenleyici: Oge<'_, Mesaj> = match self.secili_kural() {
            Some(k) => self.duzenleyici(k),
            None => container(
                column![
                    bilesen::ikon(ikon::KURALLAR, 40.0, tema::CIZGI_KOYU),
                    text("Henüz mail yok").size(16).font(KALIN).color(tema::METIN),
                    bilesen::aciklama("Burada hangi kayıtlar için, kime ve hangi içerikle mail gideceğini tanımlarsınız."),
                    bilesen::bosluk(4.0),
                    bilesen::ana_dugme("Yeni mail", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::Yeni))),
                ]
                .spacing(8)
                .align_x(Center),
            )
            .center(Fill)
            .into(),
        };
        if self.yap.kurallar.is_empty() {
            return duzenleyici;
        }
        row![liste, duzenleyici].height(Fill).into()
    }

    fn kural_listesi(&self) -> Oge<'_, Mesaj> {
        let mut liste = column![].spacing(8);
        for (i, k) in self.yap.kurallar.iter().enumerate() {
            let hata = self.kural_durumlari.get(&k.id).is_some_and(|(h, _)| !h.is_empty());
            let eksik = !sorunlar(k).is_empty();
            let renk = if !k.aktif {
                tema::YER_TUTUCU
            } else if hata || eksik {
                tema::HATA
            } else {
                tema::BASARI
            };
            let kaynak = match k.kaynak {
                KaynakTuru::Tablo if k.tablo.is_empty() => "Kaynak seçilmedi".to_string(),
                KaynakTuru::Tablo => k.tablo.clone(),
                KaynakTuru::Sorgu => "SQL sorgusu".to_string(),
            };
            let rozet = if k.aktif { bilesen::rozet(Tur::Bilgi, gonderim_kisa(k)) } else { bilesen::rozet(Tur::Notr, "Pasif") };
            liste = liste.push(
                button(
                    column![
                        row![bilesen::nokta(renk), text(&k.ad).size(14).font(KALIN).color(tema::METIN).width(Fill)]
                            .spacing(8)
                            .align_y(Center),
                        row![text(kaynak).size(12).color(tema::SOLUK).width(Fill), rozet].spacing(8).align_y(Center),
                    ]
                    .spacing(6),
                )
                .width(Fill)
                .padding([11, 13])
                .style(tema::liste_satiri(self.kural.secili == Some(i)))
                .on_press(Mesaj::Kural(KuralMesaji::Sec(i))),
            );
        }
        let ust = row![
            text(format!("{} mail", self.yap.kurallar.len())).size(13).font(KALIN).color(tema::IKINCIL).width(Fill),
            bilesen::metin_dugme("Yeni mail", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::Yeni))),
        ]
        .align_y(Center);
        container(column![ust, scrollable(liste).spacing(6).height(Fill).style(tema::kaydirma)].spacing(10))
            .padding(bilesen::ic_bosluk(20.0, 14.0, 20.0, 24.0))
            .width(310)
            .height(Fill)
            .into()
    }

    fn duzenleyici<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let mut govde = column![].spacing(16);

        // Servisin bildirdiği hata ve eksikler
        if let Some((hata, _)) = self.kural_durumlari.get(&k.id)
            && !hata.is_empty()
            && k.aktif
        {
            govde = govde.push(bilesen::serit(Tur::Hata, format!("Servis bu maili hazırlayamıyor: {hata}")));
        }
        let eksikler = sorunlar(k);
        if !eksikler.is_empty() {
            let tur = if k.aktif { Tur::Uyari } else { Tur::Notr };
            govde = govde.push(bilesen::serit(tur, format!("Tamamlanması gerekenler: {}", eksikler.join(" · "))));
        }

        govde = govde
            .push(self.genel_karti(k))
            .push(self.kaynak_karti(k))
            .push(self.kosul_karti(k))
            .push(self.gonderim_karti(k))
            .push(self.alici_karti(k))
            .push(self.icerik_karti(k))
            .push(self.deneme_karti(k));

        scrollable(container(govde).padding(bilesen::ic_bosluk(20.0, 28.0, 28.0, 8.0)).max_width(980))
            .height(Fill)
            .width(Fill)
            .style(tema::kaydirma)
            .into()
    }

    fn genel_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let ad = alan("Mail adı", None, girdi("Ör. Tahsisi bitecek taşınmazlar", &k.ad, |s| KuralMesaji::Ad(s)));
        let durum = column![
            etiket("Durum", Some("Pasif mailler gönderilmez. Maili hazırlarken pasif tutup, \"Örnek mail gönder\" ile denedikten sonra açabilirsiniz.")),
            container(
                toggler(k.aktif)
                    .label(if k.aktif { "Aktif" } else { "Pasif" })
                    .size(20)
                    .text_size(14)
                    .spacing(10)
                    .on_toggle(|b| Mesaj::Kural(KuralMesaji::Aktif(b)))
                    .style(tema::anahtar),
            )
            .height(38)
            .center_y(38),
        ]
        .spacing(6)
        .width(Shrink);
        kart(
            "Genel",
            None,
            Some(bilesen::tehlike_dugme("Maili sil", Some(ikon::SIL), Some(Mesaj::Kural(KuralMesaji::SilOnayi)))),
            row![ad, durum].spacing(24),
        )
    }

    fn kaynak_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let secici = bilesen::segment(
            &[(KaynakTuru::Tablo, "Tablo veya view"), (KaynakTuru::Sorgu, "SQL sorgusu")],
            k.kaynak,
            |t| Mesaj::Kural(KuralMesaji::Kaynak(t)),
        );
        let mut icerik = column![container(secici).width(360)].spacing(14);

        if !self.vt_ayarli() {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, "Önce Veritabanı sayfasında bağlantı bilgilerini girin."));
            return kart("Veri kaynağı", None, None, icerik);
        }

        match k.kaynak {
            KaynakTuru::Tablo => {
                let secim: Oge<'a, Mesaj> = match self.tablolar.as_ref().map(|(_, d)| d) {
                    Some(Yukleme::Hazir(v)) => {
                        let secili = v.iter().find(|t| t.sema == k.sema && t.ad == k.tablo);
                        column![
                            combo_box(&self.tablo_kutusu, "Tablo adı yazarak arayın", secili, |t| Mesaj::Kural(KuralMesaji::Tablo(t)))
                                .width(Fill)
                                .padding([8, 10])
                                .size(14)
                                .input_style(tema::girdi),
                            bilesen::aciklama(format!("{} tablo ve view arasında arayın. Adın bir kısmını yazmanız yeterli (ör. temin).", v.len())),
                        ]
                        .spacing(6)
                        .into()
                    }
                    Some(Yukleme::Hata(e)) => column![
                        bilesen::serit(Tur::Hata, format!("Tablo listesi alınamadı: {e}")),
                        bilesen::ikincil_dugme("Tekrar dene", None, Some(Mesaj::Kural(KuralMesaji::TablolariYenile))),
                    ]
                    .spacing(8)
                    .into(),
                    _ => bilesen::aciklama("Tablolar yükleniyor…"),
                };
                icerik = icerik.push(alan(
                    "Tablo / view",
                    Some("Veritabanı kullanıcısının okuyabildiği tablo ve view'ler listelenir. Join gereken durumlarda \"SQL sorgusu\"nu seçin veya veritabanında bir view hazırlayın."),
                    secim,
                ));
            }
            KaynakTuru::Sorgu => {
                let editor = text_editor(&self.kural.sorgu)
                    .placeholder("SELECT t.objectid, t.ada, t.parsel, i.adi AS il_adi\nFROM tablo t\n  LEFT JOIN iller i ON i.objectid = t.il_id\nWHERE …")
                    .on_action(|a| Mesaj::Kural(KuralMesaji::Sorgu(a)))
                    .font(MONO)
                    .size(13)
                    .height(190)
                    .padding(12)
                    .style(tema::editor);
                icerik = icerik.push(alan(
                    "SELECT sorgusu",
                    Some("Join içeren sorgular dahil her SELECT yazılabilir. Sorgu her zaman salt okunur bir işlem içinde çalışır: veritabanında ekleme, güncelleme veya silme yapamaz. Aynı adlı kolonlara AS ile farklı ad verin (ör. iller.adi AS il_adi). Sondaki noktalı virgül önemli değildir."),
                    editor,
                ));
                let durum: Oge<'a, Mesaj> = match self.kaynak_durumu(k) {
                    Some(Yukleme::Yukleniyor) => bilesen::aciklama("Doğrulanıyor…"),
                    Some(Yukleme::Hazir((v, _))) => row![
                        bilesen::ikon(ikon::ONAY, 16.0, tema::BASARI_KOYU),
                        text(format!("Sorgu geçerli, {} kolon", v.len())).size(13).color(tema::BASARI_KOYU)
                    ]
                    .spacing(6)
                    .align_y(Center)
                    .into(),
                    Some(Yukleme::Hata(_)) | None if k.sorgu.trim().is_empty() => bilesen::aciklama(""),
                    Some(Yukleme::Hata(_)) => bilesen::aciklama(""),
                    None => bilesen::aciklama("Sorgu değişti; kolonları güncellemek için doğrulayın."),
                };
                icerik = icerik.push(
                    row![
                        bilesen::ikincil_dugme(
                            "Sorguyu doğrula",
                            Some(ikon::ONAY),
                            (!k.sorgu.trim().is_empty()).then_some(Mesaj::Kural(KuralMesaji::SorguyuDogrula))
                        ),
                        durum
                    ]
                    .spacing(14)
                    .align_y(Center),
                );
            }
        }
        if let Some(Yukleme::Hata(e)) = self.kaynak_durumu(k) {
            icerik = icerik.push(bilesen::serit(Tur::Hata, e.as_str()));
        }
        kart("Veri kaynağı", None, None, icerik)
    }

    fn kosul_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let adlar: Vec<String> = self.kolonlar(k).iter().map(|c| c.ad.clone()).collect();
        let mut liste = column![].spacing(10);
        for (i, x) in k.kosullar.iter().enumerate() {
            let mut satir = row![
                pick_list(adlar.clone(), (!x.kolon.is_empty()).then(|| x.kolon.clone()), move |s| Mesaj::Kural(KuralMesaji::KosulKolon(i, s)))
                    .placeholder("Kolon")
                    .width(230)
                    .padding([8, 10])
                    .text_size(14)
                    .style(tema::secim),
                pick_list(&Islem::HEPSI[..], Some(x.islem), move |s| Mesaj::Kural(KuralMesaji::KosulIslem(i, s)))
                    .width(210)
                    .padding([8, 10])
                    .text_size(14)
                    .style(tema::secim),
            ]
            .spacing(10)
            .align_y(Center);
            if x.islem == Islem::KalanSure {
                satir = satir.push(
                    row![
                        container(girdi("30", &x.deger, move |s| KuralMesaji::KosulDeger(i, s))).width(80),
                        pick_list(&SureBirimi::HEPSI[..], Some(x.birim.unwrap_or_default()), move |b| Mesaj::Kural(KuralMesaji::KosulBirim(i, b)))
                            .width(Fill)
                            .padding([8, 10])
                            .text_size(14)
                            .style(tema::secim),
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .width(Fill),
                );
            } else if x.islem.deger_ister() {
                satir = satir.push(girdi("Değer", &x.deger, move |s| KuralMesaji::KosulDeger(i, s)));
            } else {
                satir = satir.push(bilesen::yatay_bosluk());
            }
            satir = satir.push(bilesen::ikon_dugme(ikon::KAPAT, "Koşulu kaldır", Some(Mesaj::Kural(KuralMesaji::KosulSil(i)))));
            liste = liste.push(satir);
            if x.islem == Islem::KalanSure && !x.kolon.is_empty() && x.sure().is_some() {
                liste = liste.push(bilesen::aciklama(format!(
                    "{}: tarihi bugün ile bugünden itibaren {} {} sonrası arasında olan kayıtlar (tarihi geçmiş ve boş olanlar hariç; her gün yeniden hesaplanır).",
                    x.kolon,
                    x.deger.trim(),
                    x.birim.unwrap_or_default().etiket()
                )));
            }
        }
        if adlar.is_empty() && !k.kosullar.is_empty() {
            liste = liste.push(bilesen::aciklama("Kolonları listelemek için önce veri kaynağını seçin veya sorguyu doğrulayın."));
        }
        liste = liste.push(bilesen::metin_dugme("Koşul ekle", Some(ikon::ARTI), Some(Mesaj::Kural(KuralMesaji::KosulEkle))));
        kart(
            "Koşullar",
            None,
            Some(bilesen::soru(
                "Mailde yalnızca bu koşulların hepsini sağlayan kayıtlar listelenir. \"Kalan süre (tarih)\" bir tarih kolonunu bugünden itibaren seçilen süre içinde dolan kayıtlarla sınırlar (ör. bitiş tarihine 1 aydan az kalanlar); tarihi geçmiş kayıtlar dahil edilmez ve süre her gün yeniden hesaplanır. SQL sorgusu kullanıyorsanız koşullar sorgunun sonucuna ayrıca uygulanır. Koşul eklemezseniz kaynaktaki tüm kayıtlar listelenir.",
            )),
            liste,
        )
    }

    fn gonderim_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let secenek = |deger: bool, yazi: &'a str, ipucu: &'a str, m: fn(bool) -> KuralMesaji| -> Oge<'a, Mesaj> {
            row![
                checkbox(deger).label(yazi).size(16).text_size(14).font(KALIN).on_toggle(move |b| Mesaj::Kural(m(b))).style(tema::onay_kutusu),
                bilesen::soru(ipucu),
            ]
            .spacing(6)
            .align_y(Center)
            .into()
        };
        let mut icerik = column![].spacing(16);
        icerik = icerik.push(secenek(
            k.anlik_gonder,
            "Anlık gönder: koşula yeni kayıt girince",
            "Servis veritabanını sürekli dinler (Servis ayarındaki kontrol aralığıyla, varsayılan 30 sn). Koşula daha önce olmayan bir kayıt girdiğinde, o an koşula uyan tüm kayıtlar (yenisi dahil) hemen tek mailde gönderilir. Koşuldan kayıt çıkması mail göndermez.",
            KuralMesaji::Anlik,
        ));
        if k.anlik_gonder {
            let adlar: Vec<String> = self.kolonlar(k).iter().map(|c| c.ad.clone()).collect();
            icerik = icerik.push(
                container(
                    container(alan(
                        "Anahtar kolon",
                        Some("Her kaydı tekil tanımlayan kolon (genellikle objectid veya id). Koşula yeni giren kaydı tanımak için kullanılır. Tablo seçilince birincil anahtar önerilir."),
                        pick_list(adlar, (!k.anahtar_kolon.is_empty()).then(|| k.anahtar_kolon.clone()), |s| Mesaj::Kural(KuralMesaji::Anahtar(s)))
                            .placeholder("Kolon seçin")
                            .width(Fill)
                            .padding([8, 10])
                            .text_size(14)
                            .style(tema::secim),
                    ))
                    .width(320),
                )
                .padding(iced::Padding { left: 26.0, ..iced::Padding::ZERO }),
            );
        }
        icerik = icerik.push(secenek(
            k.zamanli_gonder,
            "Zamanlanmış gönder: seçilen gün ve saatte",
            "Seçilen günlerde ve saatte, o an koşula uyan tüm kayıtlar tek mailde gönderilir (yeni kayıt olmasa da). Servis o saatte çalışmıyorsa mail, en geç 12 saat içinde açıldığında gönderilir.",
            KuralMesaji::Zamanli,
        ));
        if k.zamanli_gonder {
            let mut gunler = row![].spacing(6);
            for (g, ad) in GUNLER {
                gunler = gunler.push(bilesen::cip(ad, k.rapor_gunleri.contains(&g), Mesaj::Kural(KuralMesaji::Gun(g))));
            }
            icerik = icerik.push(
                container(
                    row![
                        alan("Günler", None, gunler),
                        container(alan("Saat", Some("24 saat biçiminde, ör. 08:30."), girdi("08:00", &k.rapor_saati, KuralMesaji::Saat))).width(150),
                    ]
                    .spacing(24),
                )
                .padding(iced::Padding { left: 26.0, ..iced::Padding::ZERO }),
            );
        }
        if !k.anlik_gonder && !k.zamanli_gonder {
            icerik = icerik.push(bilesen::serit(Tur::Bilgi, "İkisi de kapalı: mail yalnızca aktif edildiğinde veya tanımı (kaynak, koşul, gönderim ayarı, alıcı) değişip kaydedildiğinde gönderilir."));
        }
        icerik = icerik.push(bilesen::ayrac());
        icerik = icerik.push(
            row![
                checkbox(k.bos_rapor_gonder)
                    .label("Koşula uyan kayıt yoksa da gönder")
                    .size(16)
                    .text_size(14)
                    .on_toggle(|b| Mesaj::Kural(KuralMesaji::BosRapor(b)))
                    .style(tema::onay_kutusu),
                bilesen::soru("Zamanlanmış gönderimde ve tanım değişince geçerlidir. İşaretlenmezse, gönderim anında koşula uyan kayıt yoksa mail gönderilmez."),
            ]
            .spacing(6)
            .align_y(Center),
        );
        // Kaydedilmiş tanıma göre gönderimi tetikleyen bir değişiklik varsa uyarılır.
        let kayitli = self.kayitli.kurallar.iter().find(|x| x.id == k.id);
        let tetikler = k.aktif && kayitli.is_none_or(|x| !x.aktif || x.tanim_imzasi() != k.tanim_imzasi());
        if tetikler {
            icerik = icerik.push(bilesen::serit(
                Tur::Uyari,
                "Kaydettiğinizde bu mail, koşula şu an uyan tüm kayıtlarla hemen bir kez gönderilir (mail aktif edildi veya veri kaynağı, koşul, gönderim ayarı ya da alıcı değişti). Kaç kayıt olduğunu \"Eşleşen kayıtları say\" ile kontrol edin.",
            ));
        }
        kart(
            "Gönderim",
            None,
            Some(bilesen::soru(
                "Her mail, o an koşula uyan tüm kayıtları tek mailde tablo olarak gönderir; tamamı ayrıca Excel ve PDF olarak eklenir. Aynı kayıt her mailde yer alır. Anlık ve zamanlanmış gönderim ayrı ayrı açılabilir. Ayrıca mail aktif edildiğinde veya veri kaynağı, koşullar, gönderim ayarları ya da alıcılar değişip kaydedildiğinde hemen bir kez gönderilir. Konu, mesaj ve maildeki kolonlardaki değişiklikler hemen gönderim yapmaz; sonraki mailde kullanılır.",
            )),
            icerik,
        )
    }

    fn alici_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let mut icerik = column![].spacing(14);
        icerik = icerik.push(
            row![
                alan(
                    "Kime",
                    Some("Her mailin gideceği sabit adresler. Birden fazla adresi virgülle ayırın."),
                    girdi("ornek@kurum.gov.tr, ekip@kurum.gov.tr", &k.sabit_alicilar, KuralMesaji::Kime)
                ),
                alan("Bilgi (CC)", Some("Mailin bilgi olarak gideceği adresler. Virgülle ayırın."), girdi("", &k.bilgi_alicilar, KuralMesaji::Bilgi)),
            ]
            .spacing(20),
        );
        kart("Alıcılar", None, None, icerik)
    }

    fn icerik_karti<'a>(&'a self, k: &'a Kural) -> Oge<'a, Mesaj> {
        let kolonlar = self.kolonlar(k);
        let konu_ipucu = "{{kayit_sayisi}} listedeki kayıt sayısıyla, {{tarih}} bugünün tarihiyle değiştirilir.";
        let mesaj_ipucu = "{{kayit_sayisi}} listedeki kayıt sayısıyla, {{tarih}} bugünün tarihiyle değiştirilir. Kayıt tablosu {{tablo}} yazdığınız yere gelir (ayrı bir satıra yazın); {{tablo}} yoksa mesajın altına gelir. Kayıtların tamamı ekteki Excel ve PDF dosyalarındadır.";
        let mut icerik = column![
            alan("Konu", Some(konu_ipucu), girdi("{{kayit_sayisi}} kayıt - {{tarih}}", &k.konu, KuralMesaji::Konu)),
            alan(
                "Mesaj",
                Some(mesaj_ipucu),
                text_editor(&self.kural.govde)
                    .placeholder("Sayın yetkili,\n\naşağıdaki kayıtlar bilginize sunulur.")
                    .on_action(|a| Mesaj::Kural(KuralMesaji::Govde(a)))
                    .size(14)
                    .height(130)
                    .padding(12)
                    .style(tema::editor),
            ),
        ]
        .spacing(14);

        // Bu türde karşılığı olmayan alanlar mailde boş kalır: önceden uyar.
        let tablo = crate::sablon::TABLO;
        let mut gecersiz: Vec<String> = Vec::new();
        for (a, govdede) in crate::sablon::yer_tutucular(&k.konu)
            .into_iter()
            .map(|a| (a, false))
            .chain(crate::sablon::yer_tutucular(&k.govde).into_iter().map(|a| (a, true)))
        {
            let var = a == "kayit_sayisi" || a == "tarih" || (govdede && a == tablo);
            if !var && !gecersiz.contains(&a) {
                gecersiz.push(a);
            }
        }
        if !gecersiz.is_empty() {
            let adlar = gecersiz.iter().map(|a| format!("{{{{{a}}}}}")).collect::<Vec<_>>().join(", ");
            let metin = format!("{adlar} mailde boş kalır. Konu ve mesajda yalnızca {{{{kayit_sayisi}}}} ve {{{{tarih}}}}, mesajda ayrıca tablonun yeri için {{{{tablo}}}} kullanılabilir; kayıtların bilgileri maildeki tabloda ve ekteki Excel ve PDF dosyalarında yer alır. Gösterilecek kolonları aşağıdan seçin.");
            icerik = icerik.push(bilesen::serit(Tur::Uyari, metin));
        }
        if crate::sablon::yer_tutucular(&k.govde).iter().filter(|a| *a == tablo).count() > 1 {
            icerik = icerik.push(bilesen::serit(Tur::Uyari, "Mesajda birden çok {{tablo}} var; tablo yalnızca ilkinin yerine gelir, diğerleri boş kalır."));
        }

        // Eklenebilir alanlar (mesaja imlecin olduğu yere eklenir)
        let alanlar: Vec<String> = vec!["kayit_sayisi".into(), "tarih".into(), tablo.into()];
        {
            let mut cipler = row![text("Ekle:").size(12).color(tema::SOLUK)].spacing(6).align_y(Center);
            for a in alanlar {
                cipler = cipler.push(bilesen::cip(format!("{{{{{a}}}}}"), false, Mesaj::Kural(KuralMesaji::AlanEkle(a))));
            }
            icerik = icerik.push(cipler.wrap().vertical_spacing(6));
        }

        icerik = icerik.push(
            container(alan(
                "Mailde gösterilecek kayıt sayısı",
                Some("Mailin içindeki tabloda en fazla bu kadar kayıt gösterilir (1–200). Daha fazla kayıt varsa tablonun altında \"Tabloda … kaydın ilk … tanesi gösterilmektedir\" notu yer alır. Kayıtların tamamı her zaman Excel ve PDF dosyası olarak eklenir; ekler E-posta sayfasındaki mail boyutu sınırını aşmayacak şekilde hazırlanır."),
                girdi("20", &if k.onizleme_sayisi == 0 { String::new() } else { k.onizleme_sayisi.to_string() }, KuralMesaji::Onizleme),
            ))
            .width(300),
        );
        icerik = icerik.push(bilesen::ayrac()).push(self.kolon_secici(k, kolonlar));

        kart("Mail içeriği", None, None, icerik)
    }

    fn kolon_secici<'a>(&'a self, k: &'a Kural, kolonlar: &'a [Kolon]) -> Oge<'a, Mesaj> {
        let ipucu = "Seçilen kolonlar mail içindeki tabloda bu sırayla yer alır; başlıklarını değiştirebilirsiniz. Hiçbiri seçilmezse tüm kolonlar gösterilir (geometri ve ikili veri kolonları hariç). Excel ve PDF eklerinde de aynı kolonlar yer alır.";
        let secili_sayi = k.mail_kolonlari.len();
        let mut ust = row![etiket("Mailde gösterilecek kolonlar", Some(ipucu)), bilesen::yatay_bosluk()].spacing(10).align_y(Center);
        if kolonlar.len() > 8 {
            ust = ust.push(
                container(
                    text_input("Kolon ara", &self.kural.kolon_ara)
                        .on_input(|s| Mesaj::Kural(KuralMesaji::KolonAra(s)))
                        .padding([6, 10])
                        .size(13)
                        .style(tema::girdi),
                )
                .width(220),
            );
        }
        let ozet = if secili_sayi == 0 {
            "Seçim yok: tüm kolonlar gösterilir".to_string()
        } else {
            format!("{secili_sayi} kolon seçili")
        };
        ust = ust.push(bilesen::aciklama(ozet));

        if kolonlar.is_empty() && k.mail_kolonlari.is_empty() {
            return column![ust, bilesen::aciklama("Kolonları listelemek için önce veri kaynağını seçin veya sorguyu doğrulayın.")].spacing(10).into();
        }

        let mut liste = column![].spacing(2);
        let n = k.mail_kolonlari.len();
        for (i, m) in k.mail_kolonlari.iter().enumerate() {
            let tur = kolonlar.iter().find(|c| c.ad == m.kolon).map(|c| c.tur_adi.as_str()).unwrap_or("kaynakta yok");
            liste = liste.push(
                container(
                    row![
                        checkbox(true).on_toggle(|b| Mesaj::Kural(KuralMesaji::KolonSec(m.kolon.clone(), b))).size(16).style(tema::onay_kutusu),
                        column![text(&m.kolon).size(13).font(KALIN).color(tema::METIN), text(tur).size(11).color(tema::SOLUK)].width(210),
                        text_input(&m.kolon, &m.baslik)
                            .on_input(|s| Mesaj::Kural(KuralMesaji::KolonBaslik(m.kolon.clone(), s)))
                            .padding([6, 10])
                            .size(13)
                            .style(tema::girdi),
                        bilesen::ikon_dugme(ikon::YUKARI, "Yukarı taşı", (i > 0).then(|| Mesaj::Kural(KuralMesaji::KolonTasi(m.kolon.clone(), true)))),
                        bilesen::ikon_dugme(ikon::ASAGI, "Aşağı taşı", (i + 1 < n).then(|| Mesaj::Kural(KuralMesaji::KolonTasi(m.kolon.clone(), false)))),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([6, 10])
                .style(|_| container::Style { background: Some(tema::ANA_ACIK.into()), border: iced::Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }),
            );
        }
        let ara = self.kural.kolon_ara.to_lowercase();
        let mut secilmemis = 0;
        for c in kolonlar.iter().filter(|c| !k.mail_kolonlari.iter().any(|m| m.kolon == c.ad)) {
            if !ara.is_empty() && !c.ad.to_lowercase().contains(&ara) {
                continue;
            }
            secilmemis += 1;
            liste = liste.push(
                container(
                    row![
                        checkbox(false).on_toggle(|b| Mesaj::Kural(KuralMesaji::KolonSec(c.ad.clone(), b))).size(16).style(tema::onay_kutusu),
                        text(&c.ad).size(13).color(tema::IKINCIL).width(210),
                        text(&c.tur_adi).size(11).color(tema::SOLUK).width(Fill),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([7, 10]),
            );
        }
        let yukseklik = (n as f32 * 46.0 + secilmemis as f32 * 33.0 + 10.0).min(340.0);
        let kutu = container(scrollable(liste).spacing(6).height(yukseklik).style(tema::kaydirma))
            .width(Fill)
            .padding(4)
            .style(|_| container::Style { border: iced::Border { color: tema::CIZGI, width: 1.0, radius: 10.0.into() }, ..Default::default() });
        column![ust, kutu].spacing(10).into()
    }

    fn deneme_karti<'a>(&'a self, _k: &'a Kural) -> Oge<'a, Mesaj> {
        let sayi: Oge<'a, Mesaj> = match &self.kural.sayi {
            None => bilesen::aciklama("\"Eşleşen kayıtları say\": koşula şu an kaç kayıt uyduğunu gösterir; hiç uymuyorsa hangi koşulun kayıtları elediğini de gösterir."),
            Some(Yukleme::Yukleniyor) => bilesen::aciklama("Sayılıyor…"),
            Some(Yukleme::Hazir(s)) => sayim_gorunumu(s),
            Some(Yukleme::Hata(e)) => text(e.as_str()).size(13).color(tema::HATA_KOYU).into(),
        };
        let gonderiliyor = matches!(self.kural.ornek, Some(Yukleme::Yukleniyor));
        let sag = row![
            bilesen::ikincil_dugme(
                if gonderiliyor { "Gönderiliyor…" } else { "Örnek mail gönder" },
                Some(ikon::GONDER),
                (!gonderiliyor).then_some(Mesaj::Kural(KuralMesaji::OrnekGonder))
            ),
            bilesen::soru("Mail, koşula şu an uyan gerçek kayıtlarla doldurulup yalnızca E-posta sayfasındaki test adresine gönderilir (Kime ve CC'ye gitmez, Loglar'a yazılmaz). Koşula uyan tüm kayıtlar, Excel ve PDF ekleriyle birlikte gerçek maildeki gibi kullanılır. Uyan kayıt yoksa kolon adlarıyla gönderilir. Kaydetmeniz gerekmez."),
        ]
        .spacing(6)
        .align_y(Center);
        kart(
            "Dene",
            None,
            None,
            column![
                row![
                    bilesen::ikincil_dugme("Eşleşen kayıtları say", Some(ikon::ARA), Some(Mesaj::Kural(KuralMesaji::Say))),
                    bilesen::yatay_bosluk(),
                    sag
                ]
                .spacing(14)
                .align_y(Center),
                sayi,
            ]
            .spacing(12),
        )
    }
}

/// "Eşleşen kayıtları say" sonucu; 0 ise hangi koşulun kayıtları elediğini gösterir.
fn sayim_gorunumu<'a>(s: &crate::vt::Sayim) -> Oge<'a, Mesaj> {
    if s.eslesen > 0 {
        return text(format!("Koşula şu an {} kayıt uyuyor", s.eslesen)).size(13).font(KALIN).color(tema::METIN).into();
    }
    let mut c = column![text("Koşula şu an uyan kayıt yok (0)").size(13).font(KALIN).color(tema::HATA_KOYU)].spacing(3);
    if let Some(n) = s.kaynak {
        c = c.push(bilesen::aciklama(format!("Kaynakta toplam {n} kayıt var.")));
    }
    for (aciklama, n) in &s.kosullar {
        let renk = if *n == 0 { tema::HATA_KOYU } else { tema::IKINCIL };
        c = c.push(text(format!("Yalnız \"{aciklama}\" koşuluna uyan: {n}")).size(12).color(renk));
    }
    if s.kosullar.len() > 1 && s.kosullar.iter().all(|(_, n)| *n > 0) {
        c = c.push(bilesen::aciklama("Koşulların her biri tek başına kayıt buluyor, ama hepsini birlikte sağlayan kayıt yok."));
    }
    c.into()
}

/// Tek satırlık giriş kutusu.
fn girdi<'a>(yer_tutucu: &'a str, deger: &str, mesaj: impl Fn(String) -> KuralMesaji + 'a) -> Oge<'a, Mesaj> {
    text_input(yer_tutucu, deger)
        .on_input(move |s| Mesaj::Kural(mesaj(s)))
        .padding([8, 10])
        .size(14)
        .style(tema::girdi)
        .into()
}

/// Seçili kuralın alanlarını değiştiren mesajlar (saf; test edilebilir).
pub fn kurali_duzenle(k: &mut Kural, m: KuralMesaji) {
    use KuralMesaji as M;
    match m {
        M::Ad(s) => k.ad = s,
        M::Aktif(b) => k.aktif = b,
        M::Kaynak(t) => k.kaynak = t,
        M::Tablo(t) => {
            if k.sema != t.sema || k.tablo != t.ad {
                k.sema = t.sema;
                k.tablo = t.ad;
                // Başka tablonun anahtarı burada anlamsız; birincil anahtar yeniden önerilir.
                k.anahtar_kolon.clear();
            }
        }
        M::KosulEkle => k.kosullar.push(Kosul::default()),
        M::KosulKolon(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.kolon = s;
            }
        }
        M::KosulIslem(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.islem = s;
                if s == Islem::KalanSure {
                    x.birim.get_or_insert_default();
                    if x.sure().is_none() {
                        x.deger = "30".into();
                    }
                } else {
                    x.birim = None;
                }
            }
        }
        M::KosulDeger(i, s) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.deger = s;
            }
        }
        M::KosulBirim(i, b) => {
            if let Some(x) = k.kosullar.get_mut(i) {
                x.birim = Some(b);
            }
        }
        M::KosulSil(i) => {
            if i < k.kosullar.len() {
                k.kosullar.remove(i);
            }
        }
        M::Anlik(b) => k.anlik_gonder = b,
        M::Anahtar(s) => k.anahtar_kolon = s,
        M::Zamanli(b) => k.zamanli_gonder = b,
        M::Gun(g) => {
            if let Some(i) = k.rapor_gunleri.iter().position(|x| *x == g) {
                k.rapor_gunleri.remove(i);
            } else {
                k.rapor_gunleri.push(g);
                k.rapor_gunleri.sort_unstable();
            }
        }
        M::Saat(s) => k.rapor_saati = s.chars().filter(|c| c.is_ascii_digit() || *c == ':').take(5).collect(),
        M::BosRapor(b) => k.bos_rapor_gonder = b,
        M::Kime(s) => k.sabit_alicilar = s,
        M::Bilgi(s) => k.bilgi_alicilar = s,
        M::Konu(s) => k.konu = s,
        M::KolonSec(kolon, secili) => {
            if secili {
                if !k.mail_kolonlari.iter().any(|m| m.kolon == kolon) {
                    k.mail_kolonlari.push(MailKolonu { kolon, baslik: String::new() });
                }
            } else {
                k.mail_kolonlari.retain(|m| m.kolon != kolon);
            }
        }
        M::KolonBaslik(kolon, s) => {
            if let Some(m) = k.mail_kolonlari.iter_mut().find(|m| m.kolon == kolon) {
                m.baslik = s;
            }
        }
        M::KolonTasi(kolon, yukari) => {
            if let Some(i) = k.mail_kolonlari.iter().position(|m| m.kolon == kolon) {
                let j = if yukari { i.checked_sub(1) } else { (i + 1 < k.mail_kolonlari.len()).then_some(i + 1) };
                if let Some(j) = j {
                    k.mail_kolonlari.swap(i, j);
                }
            }
        }
        M::Onizleme(s) => {
            let rakam: String = s.chars().filter(char::is_ascii_digit).take(4).collect();
            k.onizleme_sayisi = rakam.parse().unwrap_or(0).min(crate::sablon::ONIZLEME_AZAMI);
        }
        _ => {}
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kural_duzenleme() {
        let mut k = Kural::default();
        kurali_duzenle(&mut k, KuralMesaji::KosulEkle);
        kurali_duzenle(&mut k, KuralMesaji::KosulKolon(0, "durum".into()));
        kurali_duzenle(&mut k, KuralMesaji::KosulDeger(0, "ONAY".into()));
        assert_eq!(k.kosullar[0], Kosul { kolon: "durum".into(), islem: Islem::Esit, deger: "ONAY".into(), birim: None });
        kurali_duzenle(&mut k, KuralMesaji::KosulIslem(0, Islem::KalanSure));
        assert_eq!((k.kosullar[0].deger.as_str(), k.kosullar[0].birim), ("30", Some(SureBirimi::Gun)), "geçersiz değer 30 güne çevrilir");
        kurali_duzenle(&mut k, KuralMesaji::KosulDeger(0, "1".into()));
        kurali_duzenle(&mut k, KuralMesaji::KosulBirim(0, SureBirimi::Ay));
        assert_eq!(k.kosullar[0].aciklama(), "durum bugünden itibaren 1 ay içinde");
        kurali_duzenle(&mut k, KuralMesaji::KosulIslem(0, Islem::Esit));
        assert_eq!(k.kosullar[0].birim, None);
        kurali_duzenle(&mut k, KuralMesaji::KosulSil(0));
        assert!(k.kosullar.is_empty());

        for c in ["a", "b", "c"] {
            kurali_duzenle(&mut k, KuralMesaji::KolonSec(c.into(), true));
        }
        kurali_duzenle(&mut k, KuralMesaji::KolonSec("a".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonTasi("c".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonTasi("a".into(), true));
        kurali_duzenle(&mut k, KuralMesaji::KolonBaslik("b".into(), "Bé".into()));
        kurali_duzenle(&mut k, KuralMesaji::KolonSec("c".into(), false));
        assert_eq!(k.mail_kolonlari, vec![MailKolonu { kolon: "a".into(), baslik: String::new() }, MailKolonu { kolon: "b".into(), baslik: "Bé".into() }]);

        kurali_duzenle(&mut k, KuralMesaji::Gun(6));
        kurali_duzenle(&mut k, KuralMesaji::Gun(1));
        assert_eq!(k.rapor_gunleri, vec![2, 3, 4, 5, 6]);
        kurali_duzenle(&mut k, KuralMesaji::Saat("08:30x9".into()));
        assert_eq!(k.rapor_saati, "08:30");

        k.anahtar_kolon = "id".into();
        kurali_duzenle(&mut k, KuralMesaji::Tablo(crate::arayuz::TabloSecenegi { sema: "public".into(), ad: "t2".into() }));
        assert!(k.anahtar_kolon.is_empty(), "tablo değişince anahtar temizlenmeli");
    }

    #[test]
    fn eksikler() {
        let mut k = Kural { konu: "x".into(), sabit_alicilar: "a@b.c".into(), tablo: "t".into(), ..Kural::default() };
        assert!(sorunlar(&k).iter().any(|s| s.contains("anahtar kolon")), "anlık varsayılan açık, anahtar gerekir");
        k.anahtar_kolon = "id".into();
        assert!(sorunlar(&k).is_empty());
        k.zamanli_gonder = true;
        k.sabit_alicilar = "bozuk adres".into();
        assert!(sorunlar(&k).iter().any(|s| s.contains("Geçersiz")));
        k.rapor_saati = "25:00".into();
        assert!(sorunlar(&k).iter().any(|s| s.contains("saati")));
        k.rapor_gunleri.clear();
        assert!(sorunlar(&k).iter().any(|s| s.contains("gün seçilmedi")));
        k.zamanli_gonder = false;
        assert!(!sorunlar(&k).iter().any(|s| s.contains("saati") || s.contains("gün")), "zamanlama kapalıyken gün/saat aranmaz");
        k.kosullar.push(Kosul { kolon: "bitis".into(), islem: Islem::KalanSure, deger: "0".into(), birim: Some(SureBirimi::Gun) });
        assert!(sorunlar(&k).iter().any(|s| s.contains("kalan süre")));
    }
}
