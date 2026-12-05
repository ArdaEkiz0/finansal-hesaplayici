//! Finansal Hesaplayici — eframe/egui masaüstü uygulaması (çevrimdışı).

mod app;
mod commands;
mod kararlar;
mod model;
mod modes;
mod render;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    // Finansal Hesaplayıcı HEDİYE ÜRÜNDÜR: lisans/deneme kapısı YOKTUR
    // (21 Kas 2026 kararı — satılmaz, süre işlemez; v5.7.6'daki kapı yanlıştı).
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
    let temel = eframe::NativeOptions {
        viewport,
        // Bozuk/14x14 kaydedilmiş pencere boyutu sonraki açılışları gizliyordu.
        persist_window: p.persist_window,
        ..Default::default()
    };

    // Ekran kartı olmayan makinelerde OpenGL 2.0+ yoktur; sırayla başka
    // çizim arka uçları denenir (ayrıntı: render.rs).
    let zorla = std::env::var("FH_RENDER")
        .ok()
        .and_then(|s| render::Arkauc::ayristir(&s));
    let tercih_yolu = render::tercih_dosyasi();
    let sira = render::deneme_sirasi(zorla, render::tercih_oku(&tercih_yolu));

    let mut hatalar: Vec<(render::Arkauc, String)> = Vec::new();
    for arkauc in sira {
        // Tercih, pencere gerçekten açıldığı anda (uygulama oluşturulurken)
        // kaydedilir; kullanıcı kapatmayı beklemeye gerek yok.
        let kaydet = zorla.is_none().then_some(tercih_yolu.as_path());
        match calistir(arkauc, &temel, kaydet) {
            Ok(()) => return Ok(()),
            Err(h) => {
                eprintln!("[render] {} başarısız: {h}", arkauc.ad());
                hatalar.push((arkauc, h));
            }
        }
    }

    let metin = render::hata_metni(&hatalar);
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Finansal Hesaplayıcı")
        .set_description(&metin)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    Err(eframe::Error::AppCreation(metin.into()))
}

/// Tek bir arka uçla pencereyi açar. Hata ya da panik `Err` olarak döner ki
/// sıradaki arka uç denenebilsin (eframe olay döngüsünü yeniden kullanır).
fn calistir(
    arkauc: render::Arkauc,
    temel: &eframe::NativeOptions,
    tercih_yolu: Option<&std::path::Path>,
) -> Result<(), String> {
    let mut options = temel.clone();
    options.run_and_return = true;
    match arkauc {
        render::Arkauc::Glow => options.renderer = eframe::Renderer::Glow,
        render::Arkauc::Wgpu => {
            options.renderer = eframe::Renderer::Wgpu;
            options.wgpu_options.wgpu_setup = wgpu_kurulumu(false);
        }
        render::Arkauc::Yazilim => {
            options.renderer = eframe::Renderer::Wgpu;
            options.wgpu_options.wgpu_setup = wgpu_kurulumu(true);
        }
    }
    let sonuc = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "Finansal Hesaplayici",
            options,
            Box::new(move |cc| {
                // Buraya gelindiyse çizim bağlamı kuruldu: bu arka uç çalışıyor.
                eprintln!("[render] {} ile açıldı", arkauc.ad());
                if let Some(yol) = tercih_yolu {
                    let _ = render::tercih_yaz(yol, arkauc);
                }
                Ok(Box::new(app::FhApp::new(cc)))
            }),
        )
    }));
    match sonuc {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(panik) => Err(panik
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panik.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_else(|| "bilinmeyen panik".to_owned())),
    }
}

/// wgpu kurulumu: tüm yerel arka uçlar (DX12/Vulkan/GL) taranır; donanım
/// GPU'su yoksa yazılımsal bağdaştırıcı (Windows'ta WARP) seçilir.
fn wgpu_kurulumu(yalniz_yazilim: bool) -> eframe::egui_wgpu::WgpuSetup {
    use eframe::egui_wgpu::WgpuSetupCreateNew;
    use eframe::wgpu;
    use std::sync::Arc;

    let mut kurulum = WgpuSetupCreateNew::without_display_handle();
    // Düşük güç tercihi tümleşik GPU'larda daha az sorun çıkarır.
    kurulum.power_preference = wgpu::PowerPreference::LowPower;
    kurulum.native_adapter_selector = Some(Arc::new(
        move |adaptorler: &[wgpu::Adapter], yuzey: Option<&wgpu::Surface<'_>>| {
            adaptorler
                .iter()
                .filter(|a| yuzey.is_none_or(|y| a.is_surface_supported(y)))
                .filter_map(|a| {
                    let bilgi = a.get_info();
                    let tur = match bilgi.device_type {
                        wgpu::DeviceType::DiscreteGpu => render::CihazTuru::Harici,
                        wgpu::DeviceType::IntegratedGpu => render::CihazTuru::Tumlesik,
                        wgpu::DeviceType::VirtualGpu => render::CihazTuru::Sanal,
                        wgpu::DeviceType::Cpu => render::CihazTuru::Yazilim,
                        wgpu::DeviceType::Other => render::CihazTuru::Diger,
                    };
                    let opengl = bilgi.backend == wgpu::Backend::Gl;
                    render::bagdastirici_puani(tur, opengl, yalniz_yazilim).map(|p| (p, a))
                })
                .min_by_key(|(p, _)| *p)
                .map(|(_, a)| a.clone())
                .ok_or_else(|| {
                    if yalniz_yazilim {
                        "yazılımsal (WARP) bağdaştırıcı bulunamadı".to_owned()
                    } else {
                        "uygun wgpu bağdaştırıcısı bulunamadı".to_owned()
                    }
                })
        },
    ));
    kurulum.into()
}
