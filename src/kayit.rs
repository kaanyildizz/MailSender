//! Gönderim kayıtları: exe dizinindeki veri\mailsender.db (SQLite).
//!
//! Kurum veritabanına hiçbir şey yazılmaz; hangi satıra mail gittiği burada
//! tutulur. Dosya kaybolursa kurallar yeniden başlatılır ve o an koşulu
//! sağlayan satırlar ATLANDI sayılır (toplu tekrar gönderim olmaz).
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
             );";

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

/// Kural (yeniden) başlatılınca koşulu o an sağlayan kayıtların dağılımı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Baslangic {
    /// Kuyruğa alınan (yeni, daha önce atlanmış veya hiç gönderilmeden iptal olmuş).
    pub kuyruga: usize,
    /// Atlanan ("Koşula şu an uyan kayıtlara da gönder" kapalı).
    pub atlanan: usize,
    /// Daha önce gönderilmiş, sırada veya gönderilemedi durumunda; dokunulmaz.
    pub onceden: usize,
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

    /// Kuralı (yeniden) başlatır.
    /// - `gonder` false: koşulu o an sağlayan, kaydı olmayan veya hiç gönderilmeden
    ///   iptal olmuş kayıtlar ATLANDI olur (mail gitmez).
    /// - `gonder` true: bunlar ve daha önce atlanmış olanlar kuyruğa alınır.
    /// Gönderilmiş, sırada bekleyen veya gönderilemedi durumundaki kayıtlara dokunulmaz.
    pub fn baslat(&mut self, kural_id: &str, kural_adi: &str, imza: &str, anahtarlar: &[String], gonder: bool, neden: &str) -> Result<Baslangic> {
        let t = simdi();
        let tx = self.c.transaction()?;
        let mut b = Baslangic::default();
        {
            let (durum, aciklama) = if gonder { ("GONDERILECEK", "") } else { ("ATLANDI", neden) };
            let mut ekle = tx.prepare(
                "INSERT OR IGNORE INTO gonderim
                     (kural_id, kural_adi, satir_anahtari, durum, son_hata, sonraki_deneme, olusturma, guncelleme)
                 VALUES (?1, ?2, ?3, ?6, ?5, ?4, ?4, ?4)",
            )?;
            // Hiç gönderilmemiş kayıtlar (atlanmış veya iptal olmuş) yeniden değerlendirilir.
            let mut ac = tx.prepare(
                "UPDATE gonderim SET durum = ?4, deneme = 0, sonraki_deneme = ?3, son_hata = ?5, guncelleme = ?3, kural_adi = ?6
                  WHERE kural_id = ?1 AND satir_anahtari = ?2
                    AND (durum = 'IPTAL' OR (durum = 'ATLANDI' AND ?4 = 'GONDERILECEK'))",
            )?;
            for a in anahtarlar {
                let n = ekle.execute(params![kural_id, kural_adi, a, t, aciklama, durum])?
                    + ac.execute(params![kural_id, a, t, durum, aciklama, kural_adi])?;
                match (n > 0, gonder) {
                    (true, true) => b.kuyruga += 1,
                    (true, false) => b.atlanan += 1,
                    (false, _) => b.onceden += 1,
                }
            }
        }
        tx.execute(
            "INSERT INTO kural_baslangic (kural_id, imza, zaman) VALUES (?1, ?2, ?3)
             ON CONFLICT (kural_id) DO UPDATE SET imza = excluded.imza, zaman = excluded.zaman",
            params![kural_id, imza, t],
        )?;
        tx.commit()?;
        Ok(b)
    }

    /// Bu kural için daha önce listelenmiş (gönderilmiş, sırada, atlanmış veya
    /// gönderilemedi) kayıtlar. Hiç gönderilmeden iptal olanlar sayılmaz: koşula
    /// yeniden uyarlarsa tekrar listelenirler.
    pub fn bilinen_anahtarlar(&self, kural_id: &str) -> Result<HashSet<String>> {
        let mut s = self.c.prepare("SELECT satir_anahtari FROM gonderim WHERE kural_id = ?1 AND durum <> 'IPTAL'")?;
        let v = s.query_map([kural_id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Satırı kuyruğa alır. Daha önce kaydı varsa false (her satıra bir kez).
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

    /// Koşula uyan kaydı kuyruğa alır: kaydı yoksa ekler, hiç gönderilmeden
    /// iptal olmuşsa yeniden açar. Diğer durumlarda false (her kayıt bir kez).
    pub fn kayit_kuyruga_al(&self, kural_id: &str, kural_adi: &str, anahtar: &str) -> Result<bool> {
        let t = simdi();
        let n = self.c.execute(
            "INSERT INTO gonderim
                 (kural_id, kural_adi, satir_anahtari, durum, sonraki_deneme, olusturma, guncelleme)
             VALUES (?1, ?2, ?3, 'GONDERILECEK', ?4, ?4, ?4)
             ON CONFLICT (kural_id, satir_anahtari) DO UPDATE
                SET durum = 'GONDERILECEK', deneme = 0, sonraki_deneme = excluded.sonraki_deneme,
                    son_hata = '', guncelleme = excluded.guncelleme, kural_adi = excluded.kural_adi
              WHERE gonderim.durum = 'IPTAL'",
            params![kural_id, kural_adi, anahtar, t],
        )?;
        Ok(n == 1)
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
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(SEMA).unwrap();
        Kayit { c }
    }

    fn durumlar(k: &Kayit) -> Vec<(String, String)> {
        let mut s = k.c.prepare("SELECT satir_anahtari, durum FROM gonderim ORDER BY satir_anahtari").unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    #[test]
    fn baslatma_secenekleri() {
        let mut k = bellekte();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Varsayılan: mevcut kayıtlar atlanır.
        assert_eq!(k.baslat("r", "R", "i1", &a(&["1", "2"]), false, "atlandı").unwrap().atlanan, 2);
        // 1 gönderilmiş olsun.
        k.c.execute("UPDATE gonderim SET durum = 'GONDERILDI' WHERE satir_anahtari = '1'", []).unwrap();
        // Seçenek açılınca: atlanmış (2) ve yeni (3) kuyruğa girer, gönderilmiş (1) değişmez.
        let b = k.baslat("r", "R", "i2", &a(&["1", "2", "3"]), true, "").unwrap();
        assert_eq!(b, Baslangic { kuyruga: 2, atlanan: 0, onceden: 1 });
        assert_eq!(
            durumlar(&k),
            vec![("1".into(), "GONDERILDI".into()), ("2".into(), "GONDERILECEK".into()), ("3".into(), "GONDERILECEK".into())]
        );
        assert_eq!(k.baslangic_imzasi("r").unwrap().as_deref(), Some("i2"));
    }

    /// Hiç gönderilmeden iptal olan kayıt koşula yeniden uyunca tekrar listelenir;
    /// gönderilmiş kayıt listelenmez.
    #[test]
    fn iptal_olan_kayit_yeniden_listelenir() {
        let mut k = bellekte();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        k.baslat("r", "R", "i1", &a(&["1", "2"]), true, "").unwrap();
        k.c.execute("UPDATE gonderim SET durum = 'GONDERILDI' WHERE satir_anahtari = '1'", []).unwrap();
        k.c.execute("UPDATE gonderim SET durum = 'IPTAL' WHERE satir_anahtari = '2'", []).unwrap();
        assert!(!k.bilinen_anahtarlar("r").unwrap().contains("2"));
        assert!(!k.kayit_kuyruga_al("r", "R", "1").unwrap(), "gönderilmiş kayıt tekrar listelenmez");
        assert!(k.kayit_kuyruga_al("r", "R", "2").unwrap(), "iptal olan kayıt yeniden kuyruğa girer");
        assert!(!k.kayit_kuyruga_al("r", "R", "2").unwrap(), "sıradaki kayıt ikinci kez alınmaz");
        // Yeniden başlatmada (seçenek açık) iptal olan kuyruğa, gönderilmiş önceden sayılır.
        k.c.execute("UPDATE gonderim SET durum = 'IPTAL' WHERE satir_anahtari = '2'", []).unwrap();
        let b = k.baslat("r", "R", "i2", &a(&["1", "2"]), true, "").unwrap();
        assert_eq!(b, Baslangic { kuyruga: 1, atlanan: 0, onceden: 1 });
        // Seçenek kapalıyken iptal olan kayıt atlanır (mail gitmez).
        k.c.execute("UPDATE gonderim SET durum = 'IPTAL' WHERE satir_anahtari = '2'", []).unwrap();
        let b = k.baslat("r", "R", "i3", &a(&["1", "2"]), false, "atlandı").unwrap();
        assert_eq!(b, Baslangic { kuyruga: 0, atlanan: 1, onceden: 1 });
        assert_eq!(durumlar(&k)[1], ("2".into(), "ATLANDI".into()));
    }

    #[test]
    fn gonderilemeyenler_tekrar() {
        let mut k = bellekte();
        k.baslat("r", "R", "i1", &["1".to_string(), "2".to_string()], true, "").unwrap();
        k.c.execute("UPDATE gonderim SET durum = 'HATA', son_hata = 'kalıcı hata: x'", []).unwrap();
        let g = k.gonderilemeyenler().unwrap();
        assert_eq!(g.get("r").map(|x| x.0), Some(2));
        assert_eq!(k.gonderilemeyenleri_tekrarla("r").unwrap(), 2);
        assert!(k.gonderilemeyenler().unwrap().is_empty());
    }
}
