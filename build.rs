//! Exe'ye Windows kaynaklarını gömer: uygulama ikonu ve manifest (DPI
//! farkındalığı, modern kontrol görünümü, yönetici yetkisi — config.toml ve
//! servis yönetimi için). Test derlemesinde MAILSENDER_YONETICISIZ=1 ile
//! yönetici isteği kapatılır.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=MAILSENDER_YONETICISIZ");
    println!("cargo:rerun-if-changed=varliklar/mailsender.ico");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let seviye = if env::var_os("MAILSENDER_YONETICISIZ").is_some() { "asInvoker" } else { "requireAdministrator" };
    let surum = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="MailSender" version="{surum}.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="{seviye}" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>
"#
    );
    let cikis = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_yolu = cikis.join("mailsender.manifest");
    fs::write(&manifest_yolu, manifest).expect("manifest yazılamadı");
    let ikon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("dizin")).join("varliklar").join("mailsender.ico");
    let rc = format!(
        "1 ICON \"{}\"\n1 24 \"{}\"\n",
        ikon.display().to_string().replace('\\', "\\\\"),
        manifest_yolu.display().to_string().replace('\\', "\\\\")
    );
    let rc_yolu = cikis.join("mailsender.rc");
    fs::write(&rc_yolu, rc).expect("rc yazılamadı");
    embed_resource::compile(&rc_yolu, embed_resource::NONE).manifest_required().expect("kaynaklar gömülemedi");
}
