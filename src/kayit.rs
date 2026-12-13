//! Gönderim kayıtları: exe dizinindeki veri\mailsender.db (SQLite).
//!
//! Kurum veritabanına hiçbir şey yazılmaz. Her satır bir gönderimdir (bir
//! mail): `satir_anahtari` "rapor:2026-12-11 08:30" (zamanlanmış) veya
//! "degisiklik:2026-12-11 15:40:12" (tanım değişti) biçimindedir. Mail o an
//! koşula uyan kayıtların tamamını içerir; kayıt başına takip yapılmaz.
//! `kural_baslangic` her mailin son tanım imzasını tutar (değişince gönderilir).
//! Anlık gönderimde `anlik_anahtar` son kontrolde koşula uyan kayıtların
//! anahtarlarını tutar; listede olmayan anahtar "koşula yeni giren kayıt"tır.
//! Gönderim satırı "anlik:2026-12-11 15:40:12" anahtarlıdır.
//!
//! Durumlar: GONDERILECEK, GONDERIMDE, GONDERILDI, HATA, IPTAL, ATLANDI.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

pub fn dosya_yolu() -> Result<PathBuf> {
    Ok(crate::exe_dizini()?.join("veri").join("mailsender.db"))
}

const SEMA: &str = "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS gonderim (
                 id             INTEGER PRIMARY KEY,
                 kural_id       TEXT    NOT NULL,
                 kural_adi      TEXT    NOT NULL DEFAULT '',
                 satir_anahtari TEXT    NOT NULL,
                 alicilar       TEXT    NOT NULL DEFAULT '',
                 durum          TEXT    NOT NULL,
                 deneme         INTEGER NOT NULL DEFAULT 0,
                 sonraki_deneme INTEGER NOT NULL DEFAULT 0,
                 son_hata       TEXT    NOT NULL DEFAULT '',
                 olusturma      INTEGER NOT NULL,
                 guncelleme     INTEGER NOT NULL,
                 gonderim       INTEGER,
                 UNIQUE (kural_id, satir_anahtari)
             );
             CREATE INDEX IF NOT EXISTS gonderim_kuyruk_ix ON gonderim (durum, sonraki_deneme);
             CREATE TABLE IF NOT EXISTS kural_durum (
                 kural_id TEXT PRIMARY KEY,
                 son_hata TEXT    NOT NULL DEFAULT '',
                 zaman    INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS kural_izleme (
                 kural_id TEXT PRIMARY KEY,
                 kontrol  INTEGER NOT NULL,
                 eslesen  INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS kural_baslangic (
                 kural_id TEXT PRIMARY KEY,
                 imza     TEXT    NOT NULL,
                 zaman    INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS anlik_taban (
                 kural_id TEXT PRIMARY KEY,
                 zaman    INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS anlik_anahtar (
                 kural_id TEXT NOT NULL,
                 anahtar  TEXT NOT NULL,
                 PRIMARY KEY (kural_id, anahtar)
             ) WITHOUT ROWID;";

pub fn simdi() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct Kayit {
    c: Connection,
}

#[derive(Debug, Clone)]
pub struct Bekleyen {
    pub id: i64,
    pub kural_id: String,
    pub satir_anahtari: String,
    pub deneme: u32,
}

impl Kayit {
    pub fn ac() -> Result<Self> {
        let yol = dosya_yolu()?;
        if let Some(d) = yol.parent() {
            std::fs::create_dir_all(d).with_context(|| format!("Veri dizini oluşturulamadı: {}", d.display()))?;
        }
        let c = Connection::open(&yol).with_context(|| format!("Kayıt dosyası açılamadı: {}", yol.display()))?;
        c.busy_timeout(Duration::from_secs(10))?;
        c.execute_batch(SEMA).context("Kayıt dosyası hazırlanamadı")?;
        Ok(Self { c })
    }

    /// Testler için bellekte kayıt deposu.
    #[cfg(test)]
    pub(crate) fn bellekte() -> Self {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(SEMA).unwrap();
        Self { c }
    }

    /// Testler için: (gönderim anahtarı, durum), anahtara göre sıralı.
    #[cfg(test)]
    pub(crate) fn durumlar(&self) -> Vec<(String, String)> {
        let mut s = self.c.prepare("SELECT satir_anahtari, durum FROM gonderim ORDER BY satir_anahtari").unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    /// Arayüz için: kayıt dosyası varsa açar (yoksa oluşturmaz).
    pub fn varsa_ac() -> Result<Option<Self>> {
        let yol = dosya_yolu()?;
        if !yol.exists() {
            return Ok(None);
        }
        let c = Connection::open_with_flags(&yol, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .with_context(|| format!("Kayıt dosyası açılamadı: {}", yol.display()))?;
        c.busy_timeout(Duration::from_secs(5))?;
        Ok(Some(Self { c }))
    }

    pub fn baslangic_imzasi(&self, kural_id: &str) -> Result<Option<String>> {
        Ok(self
            .c
            .query_row("SELECT imza FROM kural_baslangic WHERE kural_id = ?1", [kural_id], |r| r.get(0))
            .optional()?)
    }

    /// Mailin tanım imzasını kaydeder.
    pub fn imza_yaz(&self, kural_id: &str, imza: &str) -> Result<()> {
        self.c.execute(
            "INSERT INTO kural_baslangic (kural_id, imza, zaman) VALUES (?1, ?2, ?3)
             ON CONFLICT (kural_id) DO UPDATE SET imza = excluded.imza, zaman = excluded.zaman",
            params![kural_id, imza, simdi()],
        )?;
        Ok(())
    }

    /// Mail pasif: imza silinir, yeniden aktif edilince hemen gönderilir.
    pub fn imza_sil(&self, kural_id: &str) -> Result<bool> {
        Ok(self.c.execute("DELETE FROM kural_baslangic WHERE kural_id = ?1", [kural_id])? > 0)
    }

    /// Anlık gönderim: şu an koşula uyan anahtarları kaydeder ve önceki
    /// kontrolde olmayanları (koşula yeni girenleri) döner. Daha önce kayıtlı
    /// liste yoksa veya `taban_yenile` ise None (yalnızca liste kaydedilir).
    pub fn anahtarlari_guncelle(&mut self, kural_id: &str, simdiki: &[String], taban_yenile: bool) -> Result<Option<Vec<String>>> {
        let taban_var: bool = self.c.query_row("SELECT count(*) > 0 FROM anlik_taban WHERE kural_id = ?1", [kural_id], |r| r.get(0))?;
        let onceki: HashSet<String> = {
            let mut s = self.c.prepare("SELECT anahtar FROM anlik_anahtar WHERE kural_id = ?1")?;
            s.query_map([kural_id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?
        };
        let simdiki_k: HashSet<&str> = simdiki.iter().map(String::as_str).collect();
        let mut yeni: Vec<String> = simdiki_k.iter().filter(|a| !onceki.contains(**a)).map(|a| a.to_string()).collect();
        yeni.sort();
        let giden: Vec<&String> = onceki.iter().filter(|a| !simdiki_k.contains(a.as_str())).collect();
        if !yeni.is_empty() || !giden.is_empty() || !taban_var {
            let tx = self.c.transaction()?;
            {
                let mut sil = tx.prepare("DELETE FROM anlik_anahtar WHERE kural_id = ?1 AND anahtar = ?2")?;
                for a in &giden {
                    sil.execute(params![kural_id, a])?;
                }
                let mut ekle = tx.prepare("INSERT OR IGNORE INTO anlik_anahtar (kural_id, anahtar) VALUES (?1, ?2)")?;
                for a in &yeni {
                    ekle.execute(params![kural_id, a])?;
                }
            }
            tx.execute(
                "INSERT INTO anlik_taban (kural_id, zaman) VALUES (?1, ?2) ON CONFLICT (kural_id) DO UPDATE SET zaman = excluded.zaman",
                params![kural_id, simdi()],
            )?;
            tx.commit()?;
        }
        Ok((taban_var && !taban_yenile).then_some(yeni))
    }

    /// Anlık gönderim kapalı veya mail pasif: kayıtlı anahtar listesi silinir.
    pub fn anlik_sil(&self, kural_id: &str) -> Result<()> {
        self.c.execute("DELETE FROM anlik_anahtar WHERE kural_id = ?1", [kural_id])?;
        self.c.execute("DELETE FROM anlik_taban WHERE kural_id = ?1", [kural_id])?;
        Ok(())
    }

    /// Gönderimi kuyruğa alır. Aynı anahtarla daha önce kaydı varsa false.
    pub fn kuyruga_al(&self, kural_id: &str, kural_adi: &str, anahtar: &str) -> Result<bool> {
        let t = simdi();
        let n = self.c.execute(
            "INSERT OR IGNORE INTO gonderim
                 (kural_id, kural_adi, satir_anahtari, durum, sonraki_deneme, olusturma, guncelleme)
             VALUES (?1, ?2, ?3, 'GONDERILECEK', ?4, ?4, ?4)",
            params![kural_id, kural_adi, anahtar, t],
        )?;
        Ok(n == 1)
    }

    /// Gönderimi yapılmadı olarak not eder (ör. aynı anda tanım değişikliği
    /// maili gittiği için o zamanlanmış gönderim ayrıca yapılmaz).
    pub fn atlandi(&self, kural_id: &str, kural_adi: &str, anahtar: &str, neden: &str) -> Result<bool> {
        let t = simdi();
        let n = self.c.execute(
            "INSERT OR IGNORE INTO gonderim
                 (kural_id, kural_adi, satir_anahtari, durum, son_hata, sonraki_deneme, olusturma, guncelleme)
             VALUES (?1, ?2, ?3, 'ATLANDI', ?4, ?5, ?5, ?5)",
            params![kural_id, kural_adi, anahtar, neden, t],
        )?;
        Ok(n == 1)
    }

    /// Mailin sıradaki gönderimlerini iptal eder (eski sürümden kalan kayıt
    /// başına kuyruk, yeni yapıya geçişte gönderilmez).
    pub fn bekleyenleri_iptal(&self, kural_id: &str, neden: &str) -> Result<usize> {
        Ok(self.c.execute(
            "UPDATE gonderim SET durum = 'IPTAL', son_hata = ?2, guncelleme = ?3
              WHERE kural_id = ?1 AND durum = 'GONDERILECEK'",
            params![kural_id, neden, simdi()],
        )?)
    }

    /// Gönderim sırasında servis durduysa sonuç bilinmez: tekrar
    /// gönderilmez (çift mail riski), HATA yapılır; gerekirse elle tekrar.
    pub fn takilanlari_kapat(&self) -> Result<usize> {
        Ok(self.c.execute(
            "UPDATE gonderim SET durum = 'HATA', guncelleme = ?1,
                    son_hata = 'Gönderim sırasında servis durdu; sonuç bilinmiyor. Mail ulaşmadıysa Loglar sayfasından tekrar gönderin.'
              WHERE durum = 'GONDERIMDE'",
            [simdi()],
        )?)
    }

    /// Gönderilmesi gelmiş kaydı olan kurallar, en eski bekleyen önce.
    pub fn bekleyen_kurallar(&self) -> Result<Vec<String>> {
        let mut s = self.c.prepare(
            "SELECT kural_id FROM gonderim
              WHERE durum = 'GONDERILECEK' AND sonraki_deneme <= ?1
              GROUP BY kural_id ORDER BY min(sonraki_deneme), min(id)",
        )?;
        let v = s.query_map([simdi()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Bir kuralın gönderilmesi gelmiş kayıtları.
    pub fn siradakiler(&self, kural_id: &str, limit: u32) -> Result<Vec<Bekleyen>> {
        let mut s = self.c.prepare(
            "SELECT id, kural_id, satir_anahtari, deneme FROM gonderim
              WHERE durum = 'GONDERILECEK' AND sonraki_deneme <= ?1 AND kural_id = ?2
              ORDER BY sonraki_deneme, id LIMIT ?3",
        )?;
        let v = s
            .query_map(params![simdi(), kural_id, limit], |r| {
                Ok(Bekleyen { id: r.get(0)?, kural_id: r.get(1)?, satir_anahtari: r.get(2)?, deneme: r.get(3)? })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Kuralın son çalışma sonucu (arayüzde gösterilir). Boş hata: sorunsuz.
    pub fn kural_durumu_yaz(&self, kural_id: &str, hata: &str) -> Result<()> {
        self.c.execute(
            "INSERT INTO kural_durum (kural_id, son_hata, zaman) VALUES (?1, ?2, ?3)
             ON CONFLICT (kural_id) DO UPDATE SET son_hata = excluded.son_hata, zaman = excluded.zaman",
            params![kural_id, hata, simdi()],
        )?;
        Ok(())
    }

    /// Servisin bir mail için son kontrol zamanı ve o an koşula uyan kayıt sayısı.
    pub fn kural_izleme_yaz(&self, kural_id: &str, eslesen: usize) -> Result<()> {
        self.c.execute(
            "INSERT INTO kural_izleme (kural_id, kontrol, eslesen) VALUES (?1, ?2, ?3)
             ON CONFLICT (kural_id) DO UPDATE SET kontrol = excluded.kontrol, eslesen = excluded.eslesen",
            params![kural_id, simdi(), eslesen as i64],
        )?;
        Ok(())
    }

    /// kural_id -> (son kontrol zamanı, koşula uyan kayıt sayısı)
    pub fn kural_izlemeleri(&self) -> Result<HashMap<String, (i64, i64)>> {
        let mut s = self.c.prepare("SELECT kural_id, kontrol, eslesen FROM kural_izleme")?;
        let v = s
            .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// kural_id -> (son hata, zaman)
    pub fn kural_durumlari(&self) -> Result<HashMap<String, (String, i64)>> {
        let mut s = self.c.prepare("SELECT kural_id, son_hata, zaman FROM kural_durum")?;
        let v = s
            .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, i64>(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Birden çok güncellemeyi tek işlemde yapar (liste maillerinde binlerce kayıt olabilir).
    pub fn toplu<T>(&self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let tx = self.c.unchecked_transaction()?;
        let sonuc = f(self)?;
        tx.commit()?;
        Ok(sonuc)
    }

    /// SMTP ayarı değişti: ileri tarihe atılmış bekleyen kayıtlar hemen denensin.
    pub fn bekleyenleri_one_al(&self) -> Result<usize> {
        let t = simdi();
        Ok(self.c.execute(
            "UPDATE gonderim SET sonraki_deneme = ?1 WHERE durum = 'GONDERILECEK' AND sonraki_deneme > ?1",
            [t],
        )?)
    }

    /// Sunucu düzeyinde hata: kayıt kuyrukta kalır, bu deneme sayılmaz.
    pub fn geri_al(&self, id: i64, neden: &str, sn: i64) -> Result<()> {
        let t = simdi();
        self.c.execute(
            "UPDATE gonderim SET durum = 'GONDERILECEK', son_hata = ?2, guncelleme = ?3,
                    sonraki_deneme = ?3 + ?4, deneme = max(deneme - 1, 0)
              WHERE id = ?1",
            params![id, neden, t, sn],
        )?;
        Ok(())
    }

    fn durum_yaz(&self, id: i64, durum: &str, hata: &str, alicilar: Option<&str>, ek_sn: Option<i64>, deneme_artir: bool) -> Result<()> {
        let t = simdi();
        self.c.execute(
            "UPDATE gonderim
                SET durum = ?2, son_hata = ?3, guncelleme = ?4,
                    alicilar = COALESCE(?5, alicilar),
                    sonraki_deneme = COALESCE(?6, sonraki_deneme),
                    deneme = deneme + ?7,
                    gonderim = CASE WHEN ?2 = 'GONDERILDI' THEN ?4 ELSE gonderim END
              WHERE id = ?1",
            params![id, durum, hata, t, alicilar, ek_sn.map(|s| t + s), deneme_artir as i32],
        )?;
        Ok(())
    }

    pub fn gonderimde(&self, id: i64) -> Result<()> {
        self.durum_yaz(id, "GONDERIMDE", "", None, None, true)
    }

    pub fn gonderildi(&self, id: i64, alicilar: &str) -> Result<()> {
        self.durum_yaz(id, "GONDERILDI", "", Some(alicilar), None, false)
    }

    /// Durumu değiştirmeden sonraki denemeyi ileri atar (deneme sayılmaz).
    pub fn ertele(&self, id: i64, neden: &str, sn: i64) -> Result<()> {
        self.durum_yaz(id, "GONDERILECEK", neden, None, Some(sn), false)
    }

    pub fn iptal(&self, id: i64, neden: &str) -> Result<()> {
        self.durum_yaz(id, "IPTAL", neden, None, None, false)
    }

    /// Geçici hatada `tekrar_sn` sonra yeniden denenir; None ise HATA.
    pub fn basarisiz(&self, id: i64, hata: &str, alicilar: &str, tekrar_sn: Option<i64>) -> Result<()> {
        match tekrar_sn {
            Some(sn) => self.durum_yaz(id, "GONDERILECEK", hata, Some(alicilar), Some(sn), false),
            None => self.durum_yaz(id, "HATA", hata, Some(alicilar), None, false),
        }
    }

    /// Arayüz: kural başına gönderilemeyen kayıt sayısı ve en son hata.
    pub fn gonderilemeyenler(&self) -> Result<HashMap<String, (i64, String)>> {
        let mut s = self.c.prepare(
            "SELECT kural_id, count(*),
                    (SELECT son_hata FROM gonderim g2 WHERE g2.kural_id = g.kural_id AND g2.durum = 'HATA'
                      ORDER BY guncelleme DESC, id DESC LIMIT 1)
               FROM gonderim g WHERE durum = 'HATA' GROUP BY kural_id",
        )?;
        let v = s
            .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)?, r.get::<_, String>(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Arayüz: kuralın gönderilemeyen kayıtlarını yeniden kuyruğa alır.
    pub fn gonderilemeyenleri_tekrarla(&self, kural_id: &str) -> Result<usize> {
        let t = simdi();
        Ok(self.c.execute(
            "UPDATE gonderim SET durum = 'GONDERILECEK', deneme = 0, sonraki_deneme = ?2,
                    son_hata = 'Arayüzden tekrar kuyruğa alındı.', guncelleme = ?2
              WHERE kural_id = ?1 AND durum = 'HATA'",
            params![kural_id, t],
        )?)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn bellekte() -> Kayit {
        Kayit::bellekte()
    }

    fn durumlar(k: &Kayit) -> Vec<(String, String)> {
        k.durumlar()
    }

    #[test]
    fn gonderim_olaylari() {
        let k = bellekte();
        assert!(k.kuyruga_al("r", "R", "rapor:2026-12-11 08:00").unwrap());
        assert!(!k.kuyruga_al("r", "R", "rapor:2026-12-11 08:00").unwrap(), "aynı zaman ikinci kez alınmaz");
        assert!(!k.atlandi("r", "R", "rapor:2026-12-11 08:00", "x").unwrap(), "sıradaki gönderim atlanmaz");
        assert!(k.atlandi("r", "R", "rapor:2026-12-12 08:00", "x").unwrap());
        assert!(!k.kuyruga_al("r", "R", "rapor:2026-12-12 08:00").unwrap(), "atlanan zaman sonradan gönderilmez");
        assert_eq!(
            durumlar(&k),
            vec![("rapor:2026-12-11 08:00".into(), "GONDERILECEK".into()), ("rapor:2026-12-12 08:00".into(), "ATLANDI".into())]
        );
        assert_eq!(k.baslangic_imzasi("r").unwrap(), None);
        k.imza_yaz("r", "i1").unwrap();
        k.imza_yaz("r", "i2").unwrap();
        assert_eq!(k.baslangic_imzasi("r").unwrap().as_deref(), Some("i2"));
        assert!(k.imza_sil("r").unwrap());
        assert!(!k.imza_sil("r").unwrap());
        assert_eq!(k.baslangic_imzasi("r").unwrap(), None);
    }

    #[test]
    fn anlik_anahtarlar() {
        let mut k = bellekte();
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "2"]), false).unwrap(), None, "ilk liste: taban");
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["2", "1"]), false).unwrap(), Some(vec![]));
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "2", "3"]), false).unwrap(), Some(v(&["3"])));
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "3"]), false).unwrap(), Some(vec![]), "çıkan kayıt yeni sayılmaz");
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "2", "3"]), false).unwrap(), Some(v(&["2"])), "yeniden giren kayıt yenidir");
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "2", "3", "4"]), true).unwrap(), None, "taban yenilenince gönderim yok");
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["1", "2", "3", "4"]), false).unwrap(), Some(vec![]));
        assert_eq!(k.anahtarlari_guncelle("r", &v(&[]), false).unwrap(), Some(vec![]), "boş liste de taban sayılır");
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["9"]), false).unwrap(), Some(v(&["9"])));
        k.anlik_sil("r").unwrap();
        assert_eq!(k.anahtarlari_guncelle("r", &v(&["9", "10"]), false).unwrap(), None);
    }

    #[test]
    fn gonderilemeyenler_tekrar() {
        let k = bellekte();
        k.kuyruga_al("r", "R", "1").unwrap();
        k.kuyruga_al("r", "R", "2").unwrap();
        k.c.execute("UPDATE gonderim SET durum = 'HATA', son_hata = 'kalıcı hata: x'", []).unwrap();
        let g = k.gonderilemeyenler().unwrap();
        assert_eq!(g.get("r").map(|x| x.0), Some(2));
        assert_eq!(k.gonderilemeyenleri_tekrarla("r").unwrap(), 2);
        assert!(k.gonderilemeyenler().unwrap().is_empty());
    }
}
