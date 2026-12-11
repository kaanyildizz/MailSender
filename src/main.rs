//! MailSender
//!
//! Veritabanındaki tablo, view veya SELECT sorgularında tanımlanan koşulu
//! sağlayan kayıtları tek bir kurumsal e-postada tablo olarak (tamamı Excel ve
//! PDF ekinde) gönderir: yeni kayıtlar geldikçe veya zamanlanmış rapor olarak.
//!
//! - `MailSender.exe`           : yapılandırma arayüzü (çift tıklama).
//! - `MailSender.exe --servis`  : Windows servisi (servis yöneticisi başlatır).

#![windows_subsystem = "windows"]

mod arayuz;
mod ek;
mod kayit;
mod mail;
mod motor;
mod sablon;
mod servis;
mod sifreleme;
mod vt;
mod yapilandirma;

use std::path::PathBuf;

use anyhow::{Context, Result};
use tracing_appender::{non_blocking::WorkerGuard, rolling};
use tracing_subscriber::{EnvFilter, fmt, fmt::time::LocalTime, prelude::*};

fn main() {
    let arg = std::env::args().nth(1);
    let sonuc = match arg.as_deref() {
        Some(servis::SERVIS_PARAMETRESI) => servis::dagitici_baslat(),
        // Test ve sorun giderme: servisi kurmadan ön planda çalıştırır.
        Some("--on-planda") => servis::on_planda_calistir(),
        _ => arayuz::calistir().inspect_err(|e| {
            // Konsol yok: hatayı kullanıcıya pencereyle göster.
            hata_kutusu(&format!("{e:#}"));
        }),
    };
    if let Err(e) = sonuc {
        tracing::error!("{e:#}");
        std::process::exit(1);
    }
}

/// Windows ileti kutusu (arayüz açılamadığında).
pub fn hata_kutusu(metin: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let genis = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (m, b) = (genis(metin), genis("MailSender"));
    // SAFETY: İki tampon da sıfırla biten geçerli UTF-16 dizgileridir ve çağrı boyunca yaşar.
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), b.as_ptr(), MB_OK | MB_ICONERROR) };
}

/// Exe'nin bulunduğu dizin. Servisler System32'de başladığı için tüm
/// dosya yolları buna göre çözülür.
pub fn exe_dizini() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("Exe yolu alınamadı")?;
    Ok(exe.parent().context("Exe dizini bulunamadı")?.to_path_buf())
}

/// Logları exe dizinindeki logs\ klasörüne günlük dosyalar halinde yazar
/// (30 gün saklanır). Şifreler ve mail içerikleri loglanmaz.
pub fn log_baslat(on_ek: &str) -> Result<WorkerGuard> {
    let dizin = exe_dizini()?.join("logs");
    std::fs::create_dir_all(&dizin).with_context(|| format!("Log dizini oluşturulamadı: {}", dizin.display()))?;
    let dosya = rolling::Builder::new()
        .rotation(rolling::Rotation::DAILY)
        .filename_prefix(on_ek)
        .filename_suffix("log")
        .max_log_files(30)
        .build(&dizin)
        .with_context(|| format!("Log dizini açılamadı: {}", dizin.display()))?;
    let (yazici, koruyucu) = tracing_appender::non_blocking(dosya);
    let filtre = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(filtre)
        .with(fmt::layer().with_writer(yazici).with_ansi(false).with_timer(LocalTime::rfc_3339()))
        .try_init();
    std::panic::set_hook(Box::new(|bilgi| {
        tracing::error!("PANIC: {bilgi}");
    }));
    Ok(koruyucu)
}

pub fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().context("Tokio runtime oluşturulamadı")
}
