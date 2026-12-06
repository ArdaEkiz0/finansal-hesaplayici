//! Çizim arka ucu yedeğe düşme mantığı (pencere açmadan).

#[path = "../src/render.rs"]
#[allow(dead_code)]
mod render;

use render::{Arkauc, CihazTuru, bagdastirici_puani, deneme_sirasi};

#[test]
fn varsayilan_sira_once_opengl_sonra_wgpu_sonra_yazilim() {
    assert_eq!(
        deneme_sirasi(None, None),
        vec![Arkauc::Glow, Arkauc::Wgpu, Arkauc::Yazilim]
    );
}

#[test]
fn kayitli_tercih_one_alinir_ve_digerleri_yedek_kalir() {
    assert_eq!(
        deneme_sirasi(None, Some(Arkauc::Wgpu)),
        vec![Arkauc::Wgpu, Arkauc::Glow, Arkauc::Yazilim]
    );
}

#[test]
fn ortam_degiskeni_tercihi_ezer() {
    assert_eq!(
        deneme_sirasi(Some(Arkauc::Yazilim), Some(Arkauc::Wgpu)),
        vec![Arkauc::Yazilim, Arkauc::Glow, Arkauc::Wgpu]
    );
}

#[test]
fn ayristirma() {
    assert_eq!(Arkauc::ayristir(" WGPU\n"), Some(Arkauc::Wgpu));
    assert_eq!(Arkauc::ayristir("warp"), Some(Arkauc::Yazilim));
    assert_eq!(Arkauc::ayristir("opengl"), Some(Arkauc::Glow));
    assert_eq!(Arkauc::ayristir("bilinmeyen"), None);
}

#[test]
fn donanim_gpu_yazilimdan_once_secilir() {
    let gpu = bagdastirici_puani(CihazTuru::Tumlesik, false, false).unwrap();
    let warp = bagdastirici_puani(CihazTuru::Yazilim, false, false).unwrap();
    assert!(gpu < warp);
    // Aynı türde DX12/Vulkan, OpenGL'den önce.
    let gl = bagdastirici_puani(CihazTuru::Tumlesik, true, false).unwrap();
    assert!(gpu < gl);
}

#[test]
fn yalniz_yazilim_modunda_donanim_elenir() {
    assert_eq!(bagdastirici_puani(CihazTuru::Harici, false, true), None);
    assert!(bagdastirici_puani(CihazTuru::Yazilim, false, true).is_some());
}

#[test]
fn tercih_dosyasi_yaz_oku_ve_varsayilanda_sil() {
    let dizin = std::env::temp_dir().join(format!("fh-render-test-{}", std::process::id()));
    let yol = dizin.join("render.txt");
    render::tercih_yaz(&yol, Arkauc::Wgpu).unwrap();
    assert_eq!(render::tercih_oku(&yol), Some(Arkauc::Wgpu));
    render::tercih_yaz(&yol, Arkauc::Glow).unwrap();
    assert!(!yol.exists());
    assert_eq!(render::tercih_oku(&yol), None);
    // Dosya yokken varsayılanı yazmak hata vermez.
    render::tercih_yaz(&yol, Arkauc::Glow).unwrap();
    let _ = std::fs::remove_dir_all(dizin);
}

#[test]
fn hata_metni_her_denemeyi_listeler() {
    let m = render::hata_metni(&[
        (Arkauc::Glow, "egui_glow requires opengl 2.0+".into()),
        (Arkauc::Wgpu, "adapter yok".into()),
    ]);
    assert!(m.contains("glow: egui_glow requires opengl 2.0+"));
    assert!(m.contains("wgpu: adapter yok"));
}
