//! Finansal Hesaplayici — eframe/egui masaüstü uygulaması (çevrimdışı).

// Sürüm derlemesinde arkada siyah konsol penceresi açılmasın. Hatalar artık
// konsola değil, mesaj kutusuna yazılır (bkz. `acilamadi_goster`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod cizici;
mod commands;
mod kararlar;
mod model;
mod modes;
mod theme;

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use cizici::Cizici;
use eframe::egui;

fn secenekler(c: Cizici) -> eframe::NativeOptions {
    let p = model::PENCERE_AYARLARI;
    // Maksimum açılış: pencere ekrana sığar, küçük görünmez. Ölçü yalnızca
    // kullanıcı pencereyi geri restore ettiğinde (maksimum kapalıyken) kullanılır.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Finansal Hesaplayıcı")
        // OS başlık çubuğu kaldırılır: üst şeritteki ─ □ × tek kontrol seti olur.
        .with_decorations(false)
        .with_min_inner_size(p.min_inner_size);
    viewport = if p.maksimum_acilis {
        viewport.with_maximized(true)
    } else {
        viewport.with_inner_size(p.inner_size)
    };

    let mut wgpu_options = eframe::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(yeni) = &mut wgpu_options.wgpu_setup {
        // Windows'ta yalnız DirectX 12: ekran kartı yoksa wgpu otomatik olarak
        // WARP yazılım bağdaştırıcısını seçer. (WGPU_BACKEND ile değiştirilebilir.)
        #[cfg(windows)]
        {
            yeni.instance_descriptor.backends =
                eframe::wgpu::Backends::from_env().unwrap_or(eframe::wgpu::Backends::DX12);
        }
        #[cfg(not(windows))]
        let _ = yeni;
    }

    eframe::NativeOptions {
        viewport,
        // Bozuk/14x14 kaydedilmiş pencere boyutu sonraki açılışları gizliyordu.
        persist_window: p.persist_window,
        renderer: match c {
            Cizici::Wgpu => eframe::Renderer::Wgpu,
            Cizici::Glow => eframe::Renderer::Glow,
        },
        // Hata olursa süreç kapanmadan dönsün ki diğer arka uç denenebilsin.
        run_and_return: true,
        wgpu_options,
        ..Default::default()
    }
}

fn main() {
    // Finansal Hesaplayıcı HEDİYE ÜRÜNDÜR: lisans/deneme kapısı YOKTUR
    // (21 Kas 2026 kararı — satılmaz, süre işlemez; v5.7.6'daki kapı yanlıştı).
    let ortam = std::env::var("FH_CIZICI").ok();
    // CI açılış testi: ayarlıysa birkaç kare çizilince sonuç bu dosyaya yazılır
    // ve pencere kendiliğinden kapanır; hata olursa mesaj kutusu gösterilmez.
    let test_dosyasi = std::env::var_os("FH_ACILIS_TESTI").map(std::path::PathBuf::from);
    let mut hatalar: Vec<(&str, String)> = Vec::new();

    for c in cizici::deneme_sirasi(ortam.as_deref()) {
        // Uygulama oluşturulduysa çizici çalışmış demektir; sonraki bir hata
        // kullanım sırasında olmuştur ve uygulamayı ikinci kez açmayız.
        let acildi = Rc::new(Cell::new(false));
        let acildi_ic = Rc::clone(&acildi);
        let sonuc = catch_unwind(AssertUnwindSafe(|| {
            eframe::run_native(
                "Finansal Hesaplayici",
                secenekler(c),
                Box::new({
                    let test_dosyasi = test_dosyasi.clone();
                    move |cc| {
                        acildi_ic.set(true);
                        let uygulama = app::FhApp::new(cc);
                        Ok(match test_dosyasi {
                            Some(dosya) => Box::new(AcilisTesti {
                                ic: uygulama,
                                dosya,
                                kare: 0,
                                bilgi: cizici_bilgisi(c, cc),
                            }) as Box<dyn eframe::App>,
                            None => Box::new(uygulama),
                        })
                    }
                }),
            )
        }));
        let hata = match sonuc {
            Ok(Ok(())) => return,
            Ok(Err(e)) => e.to_string(),
            Err(panik) => panik_metni(&panik),
        };
        eprintln!("{}: {hata}", c.ad());
        hatalar.push((c.ad(), hata));
        if acildi.get() {
            break;
        }
    }

    let metin = cizici::acilamadi_metni(model::SURUM, &hatalar);
    match test_dosyasi {
        Some(dosya) => {
            let _ = std::fs::write(dosya, format!("HATA\n{metin}"));
        }
        None => acilamadi_goster(&metin),
    }
    std::process::exit(1);
}

/// Hangi arka uç ve bağdaştırıcıyla açıldığı (yalnız açılış testinde yazılır).
fn cizici_bilgisi(c: Cizici, cc: &eframe::CreationContext<'_>) -> String {
    match &cc.wgpu_render_state {
        Some(rs) => {
            let i = rs.adapter.get_info();
            format!(
                "{} | bagdastirici: {} | tur: {:?} | arka uc: {:?}",
                c.ad(),
                i.name,
                i.device_type,
                i.backend
            )
        }
        None => c.ad().to_string(),
    }
}

/// CI açılış testi sarmalayıcısı: gerçek uygulamayı birkaç kare çizer,
/// sonucu dosyaya yazar ve pencereyi kapatır.
struct AcilisTesti {
    ic: app::FhApp,
    dosya: std::path::PathBuf,
    kare: u32,
    bilgi: String,
}

impl eframe::App for AcilisTesti {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        eframe::App::ui(&mut self.ic, ui, frame);
        self.kare += 1;
        if self.kare == 5 {
            let _ = std::fs::write(&self.dosya, format!("TAMAM\n{}\n", self.bilgi));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint();
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        eframe::App::clear_color(&self.ic, visuals)
    }
}

fn panik_metni(p: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "beklenmeyen hata".to_string()
    }
}

fn acilamadi_goster(metin: &str) {
    eprintln!("{metin}");
    // Yerel Windows mesaj kutusu: ekran kartı gerektirmez.
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Finansal Hesaplayıcı açılamadı")
        .set_description(metin)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
