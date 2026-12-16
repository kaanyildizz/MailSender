//! Windows servisi: SCM ile konuşma (servis olarak çalışma) ve arayüzden
//! servisi kurma, kaldırma, başlatma, durdurma.

use std::{
    ffi::{OsStr, OsString},
    process::Command,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use tokio::sync::watch;
use windows_service::{
    define_windows_service,
    service::{
        ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept, ServiceErrorControl,
        ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState,
        ServiceStatus, ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
    service_manager::{ServiceManager, ServiceManagerAccess},
};

use crate::{exe_dizini, log_baslat, motor};

pub const SERVIS_ADI: &str = "MailSender";
pub const SERVIS_HESABI: &str = "NT SERVICE\\MailSender";
/// SCM'nin servisi başlatırken verdiği parametre.
pub const SERVIS_PARAMETRESI: &str = "--servis";

// ------------------------------------------------------------------
// Servis olarak çalışma
// ------------------------------------------------------------------

define_windows_service!(ffi_servis_main, servis_main);

pub fn dagitici_baslat() -> Result<()> {
    service_dispatcher::start(SERVIS_ADI, ffi_servis_main).context("Servis yöneticisine bağlanılamadı")
}

fn servis_main(_args: Vec<OsString>) {
    let _koruyucu = log_baslat("mailsender").ok();
    if let Err(e) = servis_calistir() {
        tracing::error!("Servis hata ile durdu: {e:#}");
    }
}

fn servis_calistir() -> Result<()> {
    let (dur_tx, dur_rx) = watch::channel(false);
    let isleyici = move |kontrol| match kontrol {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = dur_tx.send(true);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let durum = service_control_handler::register(SERVIS_ADI, isleyici)?;
    let bildir = |state: ServiceState, cikis: u32| {
        durum.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(cikis),
            checkpoint: 0,
            wait_hint: Duration::from_secs(30),
            process_id: None,
        })
    };
    bildir(ServiceState::Running, 0)?;
    let sonuc = crate::runtime().and_then(|rt| rt.block_on(motor::calistir(dur_rx)));
    // Hata ile çıkış kodu 1: kurtarma ayarları servisi yeniden başlatır.
    bildir(ServiceState::Stopped, if sonuc.is_ok() { 0 } else { 1 })?;
    sonuc
}

/// Test için: servisi ön planda çalıştırır (süreç sonlandırılınca durur).
pub fn on_planda_calistir() -> Result<()> {
    let _koruyucu = log_baslat("mailsender")?;
    let (_dur_tx, dur_rx) = watch::channel(false);
    crate::runtime()?.block_on(motor::calistir(dur_rx))
}

// ------------------------------------------------------------------
// Servis yönetimi (arayüz)
// ------------------------------------------------------------------

fn yonetici(erisim: ServiceManagerAccess) -> Result<ServiceManager> {
    ServiceManager::local_computer(None::<&str>, erisim)
        .context("Servis yöneticisi açılamadı (programı yönetici olarak çalıştırın)")
}

/// Servisin durumu: None = kurulu değil.
pub fn durum() -> Result<Option<ServiceState>> {
    let y = yonetici(ServiceManagerAccess::CONNECT)?;
    match y.open_service(SERVIS_ADI, ServiceAccess::QUERY_STATUS) {
        Ok(s) => Ok(Some(s.query_status()?.current_state)),
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => Ok(None),
        Err(e) => Err(e).context("Servis durumu okunamadı"),
    }
}

/// Kurulu servisin çalıştırdığı exe'nin yolu (servis başka bir klasörden
/// kurulmuş olabilir). None = kurulu değil.
pub fn kurulu_exe() -> Result<Option<std::path::PathBuf>> {
    let y = yonetici(ServiceManagerAccess::CONNECT)?;
    match y.open_service(SERVIS_ADI, ServiceAccess::QUERY_CONFIG) {
        Ok(s) => {
            // Komut satırı: "C:\...\MailSender.exe" --servis
            let satir = s.query_config().context("Servis ayarı okunamadı")?.executable_path.to_string_lossy().into_owned();
            let yol = match satir.strip_prefix('"') {
                Some(r) => r.split('"').next().unwrap_or(r).to_string(),
                None => satir.split(" --").next().unwrap_or(&satir).trim().to_string(),
            };
            Ok(Some(yol.into()))
        }
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => Ok(None),
        Err(e) => Err(e).context("Servis ayarı okunamadı"),
    }
}

pub fn durum_metni(d: Option<ServiceState>) -> &'static str {
    match d {
        None => "Kurulu değil",
        Some(ServiceState::Running) => "Çalışıyor",
        Some(ServiceState::Stopped) => "Durdu",
        Some(ServiceState::StartPending) => "Başlıyor",
        Some(ServiceState::StopPending) => "Duruyor",
        Some(_) => "Bekliyor",
    }
}

fn icacls(argumanlar: &[&OsStr]) -> Result<()> {
    let cikti = Command::new("icacls.exe").args(argumanlar).output().context("icacls çalıştırılamadı")?;
    if !cikti.status.success() {
        bail!("icacls başarısız: {}", String::from_utf8_lossy(&cikti.stdout).trim());
    }
    Ok(())
}

/// Dosya izinleri: servis hesabı exe dizinini okur, logs ve veri dizinine
/// yazar, config.toml'u sadece okur. config.toml'u başka hiçbir standart
/// kullanıcı okuyamaz (SYSTEM ve Administrators hariç).
pub fn izinleri_ayarla() -> Result<()> {
    let dizin = exe_dizini()?;
    let logs = dizin.join("logs");
    let veri = dizin.join("veri");
    std::fs::create_dir_all(&logs)?;
    std::fs::create_dir_all(&veri)?;
    let config = crate::yapilandirma::dosya_yolu()?;
    if !config.exists() {
        crate::yapilandirma::Yapilandirma::default().kaydet()?;
    }
    let hesap_rx = format!("{SERVIS_HESABI}:(OI)(CI)(RX)");
    let hesap_m = format!("{SERVIS_HESABI}:(OI)(CI)(M)");
    icacls(&[dizin.as_os_str(), "/grant".as_ref(), hesap_rx.as_ref()])?;
    icacls(&[logs.as_os_str(), "/grant".as_ref(), hesap_m.as_ref()])?;
    icacls(&[veri.as_os_str(), "/grant".as_ref(), hesap_m.as_ref()])?;
    let hesap_r = format!("{SERVIS_HESABI}:(R)");
    icacls(&[
        config.as_os_str(),
        "/inheritance:r".as_ref(),
        "/grant:r".as_ref(),
        "*S-1-5-18:(F)".as_ref(),
        "*S-1-5-32-544:(F)".as_ref(),
        hesap_r.as_ref(),
    ])?;
    Ok(())
}

pub fn kur() -> Result<()> {
    if durum()?.is_some() {
        bail!("Servis zaten kurulu");
    }
    let exe = std::env::current_exe()?;
    let y = yonetici(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let bilgi = ServiceInfo {
        name: SERVIS_ADI.into(),
        display_name: "MailSender".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec![SERVIS_PARAMETRESI.into()],
        dependencies: vec![],
        account_name: Some(SERVIS_HESABI.into()),
        account_password: None,
    };
    let s = y
        .create_service(&bilgi, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::DELETE)
        .context("Servis oluşturulamadı")?;
    let ayarla = || -> Result<()> {
        s.set_description("Veritabanındaki koşullara göre e-posta gönderir. Yapılandırma: MailSender.exe")?;
        s.set_delayed_auto_start(true)?;
        s.update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![
                ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) },
                ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(10) },
                ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(30) },
            ]),
        })?;
        s.set_failure_actions_on_non_crash_failures(true)?;
        izinleri_ayarla()?;
        s.start::<&OsStr>(&[]).context("Servis başlatılamadı")?;
        Ok(())
    };
    if let Err(e) = ayarla() {
        let _ = s.delete();
        return Err(e.context("Kurulum geri alındı"));
    }
    Ok(())
}

fn bekle(s: &windows_service::service::Service, hedef: ServiceState) -> Result<()> {
    for _ in 0..60 {
        if s.query_status()?.current_state == hedef {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    bail!("Servis 30 sn içinde beklenen duruma geçmedi")
}

pub fn baslat() -> Result<()> {
    let y = yonetici(ServiceManagerAccess::CONNECT)?;
    let s = y.open_service(SERVIS_ADI, ServiceAccess::START | ServiceAccess::QUERY_STATUS)?;
    if s.query_status()?.current_state != ServiceState::Running {
        s.start::<&OsStr>(&[])?;
        bekle(&s, ServiceState::Running)?;
    }
    Ok(())
}

pub fn durdur() -> Result<()> {
    let y = yonetici(ServiceManagerAccess::CONNECT)?;
    let s = y.open_service(SERVIS_ADI, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)?;
    if s.query_status()?.current_state != ServiceState::Stopped {
        s.stop()?;
        bekle(&s, ServiceState::Stopped)?;
    }
    Ok(())
}

pub fn kaldir() -> Result<()> {
    let _ = durdur();
    let y = yonetici(ServiceManagerAccess::CONNECT)?;
    let s = y.open_service(SERVIS_ADI, ServiceAccess::DELETE)?;
    s.delete().context("Servis kaldırılamadı")?;
    Ok(())
}
