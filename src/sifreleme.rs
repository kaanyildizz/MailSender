//! config.toml içindeki gizli alanların (veritabanı ve SMTP şifresi) şifrelenmesi.
//!
//! Windows DPAPI makine kapsamında kullanılır: aynı sunucudaki servis hesabı
//! da arayüzü açan yönetici de çözebilir; dosya başka bir makineye
//! kopyalanırsa çözülemez. Anahtar aynı makinede durduğu için bu, sunucuda
//! yönetici olan birine karşı değil, dosyanın kopyalanmasına karşı korur;
//! asıl koruma dosya izinleridir (servis kurulumu config.toml'u kilitler).

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use windows_sys::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
        CryptUnprotectData,
    },
};

/// Şifreli değerlerin config.toml'daki ön eki.
pub const ON_EK: &str = "dpapi:";

/// Uygulamaya özgü ek anahtar: başka bir uygulamanın DPAPI verisiyle karışmaz.
const EK_ANAHTAR: &[u8] = b"MailSender/config/v1";

fn blob(veri: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: veri.len() as u32, pbData: veri.as_ptr() as *mut u8 }
}

fn blob_al(cikti: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: DPAPI başarılı döndüğünde pbData, cbData baytlık geçerli bir
    // tampondur ve LocalFree ile serbest bırakılmalıdır.
    unsafe {
        let v = std::slice::from_raw_parts(cikti.pbData, cikti.cbData as usize).to_vec();
        LocalFree(cikti.pbData as HLOCAL);
        v
    }
}

/// Düz metni `dpapi:BASE64` biçimine çevirir. Boş metin boş kalır.
pub fn sifrele(duz: &str) -> Result<String> {
    if duz.is_empty() {
        return Ok(String::new());
    }
    let girdi = blob(duz.as_bytes());
    let ek = blob(EK_ANAHTAR);
    let mut cikti = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: Tüm işaretçiler bu çağrı boyunca geçerli yerel tamponları gösterir.
    let ok = unsafe {
        CryptProtectData(
            &girdi,
            std::ptr::null(),
            &ek,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_LOCAL_MACHINE | CRYPTPROTECT_UI_FORBIDDEN,
            &mut cikti,
        )
    };
    if ok == 0 {
        bail!("Şifreleme başarısız: {}", std::io::Error::last_os_error());
    }
    Ok(format!("{ON_EK}{}", STANDARD.encode(blob_al(cikti))))
}

/// `dpapi:` ile başlayan değeri çözer. Ön eki olmayan değer elle yazılmış
/// düz metin kabul edilir ve aynen döner (arayüzde kaydedilince şifrelenir).
pub fn coz(deger: &str) -> Result<String> {
    let Some(b64) = deger.strip_prefix(ON_EK) else {
        return Ok(deger.to_string());
    };
    let ham = STANDARD.decode(b64.trim()).context("Şifreli değer bozuk (base64)")?;
    let girdi = blob(&ham);
    let ek = blob(EK_ANAHTAR);
    let mut cikti = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: Tüm işaretçiler bu çağrı boyunca geçerli yerel tamponları gösterir.
    let ok = unsafe {
        CryptUnprotectData(
            &girdi,
            std::ptr::null_mut(),
            &ek,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut cikti,
        )
    };
    if ok == 0 {
        bail!(
            "Şifreli değer çözülemedi ({}). config.toml başka bir sunucudan kopyalandıysa \
             şifreleri arayüzden yeniden girip kaydedin.",
            std::io::Error::last_os_error()
        );
    }
    String::from_utf8(blob_al(cikti)).context("Çözülen değer UTF-8 değil")
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn gidis_donus() {
        let s = sifrele("Gizli ş\"'\\ 123").unwrap();
        assert!(s.starts_with(ON_EK));
        assert_eq!(coz(&s).unwrap(), "Gizli ş\"'\\ 123");
        assert_eq!(coz("duz").unwrap(), "duz");
        assert_eq!(sifrele("").unwrap(), "");
    }
}
