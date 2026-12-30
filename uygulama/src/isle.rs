//! Tek fotoğrafın yolu: oku, küçült, düzelt, logo bas, sıkıştır.

use corseus_ortak::image::{self, imageops, ColorType, DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader, Rgba, RgbaImage};
use fast_image_resize as fir;
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Logo {
    Yok,
    Resim,
    Yazi,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Ayar {
    /// Uzun kenar; 0 ise boy değişmez.
    pub boy: u32,
    pub png: bool,
    pub kalite: u32,
    pub isik: bool,
    pub renk: bool,
    pub keskin: bool,
    pub logo: Logo,
    pub yazi: String,
    /// Soldan sağa, yukarıdan aşağı 0-8.
    pub yer: u8,
    pub logo_boy: u32,
    pub logo_koyu: u32,
    pub yeni_ad: String,
    pub klasor: Option<PathBuf>,
}
impl Default for Ayar {
    fn default() -> Self {
        Ayar { boy: 1600, png: false, kalite: 85, isik: true, renk: true, keskin: true, logo: Logo::Yok, yazi: String::new(), yer: 8, logo_boy: 20, logo_koyu: 85, yeni_ad: String::new(), klasor: None }
    }
}

/// Açılmış fotoğraf: 3 (RGB) ya da 4 (saydamlı) baytlık noktalar.
#[derive(Clone)]
pub struct Foto {
    pub en: u32,
    pub boy: u32,
    pub kat: usize,
    pub veri: Vec<u8>,
    pub icc: Option<Vec<u8>>,
}

pub fn oku(yol: &Path) -> Result<Foto, String> {
    let f = || -> image::ImageResult<Foto> {
        let mut d = ImageReader::open(yol)?.with_guessed_format()?.into_decoder()?;
        let yon = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        // Yalnız RGB renk profili taşınır; baskı (CMYK) profili yeni dosyada renkleri bozar.
        let icc = d.icc_profile().ok().flatten().filter(|p| p.get(16..20) == Some(b"RGB "));
        let mut r = DynamicImage::from_decoder(d)?;
        r.apply_orientation(yon);
        let (en, boy) = (r.width(), r.height());
        let (kat, veri) = if r.color().has_alpha() { (4, r.into_rgba8().into_raw()) } else { (3, r.into_rgb8().into_raw()) };
        Ok(Foto { en, boy, kat, veri, icc })
    };
    f().map_err(|e| e.to_string())
}

/// Yeni ölçü; fotoğraf hiçbir zaman büyütülmez.
pub fn olcu(en: u32, boy: u32, uzun: u32) -> (u32, u32) {
    let u = en.max(boy);
    if uzun == 0 || u <= uzun {
        return (en, boy);
    }
    let k = |x: u32| ((x as f64 * uzun as f64 / u as f64).round() as u32).max(1);
    (k(en), k(boy))
}

pub fn kucult(f: &Foto, uzun: u32) -> Result<Foto, String> {
    let (en, boy) = olcu(f.en, f.boy, uzun);
    if (en, boy) == (f.en, f.boy) {
        return Ok(f.clone());
    }
    let tur = if f.kat == 4 { fir::PixelType::U8x4 } else { fir::PixelType::U8x3 };
    let kaynak = fir::images::ImageRef::new(f.en, f.boy, &f.veri, tur).map_err(|e| e.to_string())?;
    let mut hedef = fir::images::Image::new(en, boy, tur);
    let s = fir::ResizeOptions::new().resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Lanczos3)).use_alpha(f.kat == 4);
    fir::Resizer::new().resize(&kaynak, &mut hedef, &s).map_err(|e| e.to_string())?;
    Ok(Foto { en, boy, kat: f.kat, veri: hedef.into_vec(), icc: f.icc.clone() })
}

fn parlak(p: &[u8]) -> u32 {
    (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8
}

/// Soluk ya da karanlık fotoğrafın ışığını açar; zaten iyiyse neredeyse dokunmaz.
fn isik(f: &mut Foto) {
    let mut h = [0u32; 256];
    let adim = (f.veri.len() / f.kat / 200_000).max(1) * f.kat;
    for p in f.veri.chunks_exact(f.kat).step_by(adim / f.kat) {
        h[parlak(p) as usize] += 1;
    }
    let n: u32 = h.iter().sum();
    let ara = |oran: f32| {
        let mut t = 0;
        h.iter().position(|x| {
            t += x;
            t as f32 >= n as f32 * oran
        })
        .unwrap_or(255) as f32
    };
    // Uçlar en çok bu kadar çekilir: gece fotoğrafı gündüze dönmesin.
    let alt = ara(0.005).min(48.0) * 0.85;
    let ust = 255.0 - (255.0 - ara(0.995)).min(95.0) * 0.85;
    if ust - alt < 40.0 {
        return;
    }
    let orta = ((ara(0.5) - alt) / (ust - alt)).clamp(0.02, 0.98);
    let gama = (0.46f32.ln() / orta.ln()).clamp(0.72, 1.12);
    let gama = 1.0 + (gama - 1.0) * 0.7;
    let lut: Vec<u8> = (0..256).map(|i| (((i as f32 - alt) / (ust - alt)).clamp(0.0, 1.0).powf(gama) * 255.0).round() as u8).collect();
    for p in f.veri.chunks_exact_mut(f.kat) {
        for c in &mut p[..3] {
            *c = lut[*c as usize];
        }
    }
}

/// Soluk renkleri canlandırır; zaten doygun olana az dokunur.
fn renk(f: &mut Foto) {
    for p in f.veri.chunks_exact_mut(f.kat) {
        let (b, k) = (p[0].max(p[1]).max(p[2]) as i32, p[0].min(p[1]).min(p[2]) as i32);
        let l = parlak(p) as i32;
        // 256 = aynı; en çok +%30.
        let g = 256 + 77 * (255 - (b - k)) / 255;
        for c in &mut p[..3] {
            *c = (l + (((*c as i32 - l) * g) >> 8)).clamp(0, 255) as u8;
        }
    }
}

/// Küçülürken yumuşayan kenarları geri getirir.
fn keskin(f: &mut Foto) {
    let (en, boy) = (f.en as usize, f.boy as usize);
    if en < 3 || boy < 3 {
        return;
    }
    let l: Vec<i16> = f.veri.chunks_exact(f.kat).map(|p| parlak(p) as i16).collect();
    for y in 1..boy - 1 {
        let (u, o, a) = (&l[(y - 1) * en..y * en], &l[y * en..(y + 1) * en], &l[(y + 1) * en..(y + 2) * en]);
        let satir = &mut f.veri[y * en * f.kat..(y + 1) * en * f.kat];
        for x in 1..en - 1 {
            let cevre = (u[x - 1] + u[x + 1] + a[x - 1] + a[x + 1] + 2 * (u[x] + a[x] + o[x - 1] + o[x + 1])) as i32 / 12;
            let d = o[x] as i32 - cevre;
            // Küçük oynamalar kumlanmadır, büyütülmez.
            if d.abs() < 3 {
                continue;
            }
            let ek = (d * 9 / 16).clamp(-28, 28);
            for c in &mut satir[x * f.kat..x * f.kat + 3] {
                *c = (*c as i32 + ek).clamp(0, 255) as u8;
            }
        }
    }
}

/// Basılacak logo: resim ya da yazı tipi hazır, her fotoğrafın boyuna göre ölçülür.
pub enum Damga {
    Resim(RgbaImage),
    Yazi(String, ab_glyph::FontVec),
}
impl Damga {
    pub fn hazirla(a: &Ayar, logo: &Path) -> Result<Option<Damga>, String> {
        match a.logo {
            Logo::Resim if logo.is_file() => Ok(Some(Damga::Resim(image::open(logo).map_err(|e| e.to_string())?.into_rgba8()))),
            Logo::Yazi if !a.yazi.trim().is_empty() => {
                let k = PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
                let b = std::fs::read(k.join("segoeuib.ttf")).or_else(|_| std::fs::read(k.join("arialbd.ttf"))).map_err(|e| e.to_string())?;
                Ok(Some(Damga::Yazi(a.yazi.trim().into(), ab_glyph::FontVec::try_from_vec(b).map_err(|e| e.to_string())?)))
            }
            _ => Ok(None),
        }
    }
    fn olc(&self, en: u32, boy: u32) -> RgbaImage {
        match self {
            Damga::Resim(r) => {
                let o = (en as f32 / r.width() as f32).min(boy as f32 / r.height() as f32);
                let (w, h) = (((r.width() as f32 * o) as u32).max(1), ((r.height() as f32 * o) as u32).max(1));
                let f = Foto { en: r.width(), boy: r.height(), kat: 4, veri: r.as_raw().clone(), icc: None };
                if o < 1.0 {
                    if let Some(i) = kucult(&f, w.max(h)).ok().and_then(|k| RgbaImage::from_raw(k.en, k.boy, k.veri)) {
                        return i;
                    }
                }
                imageops::resize(r, w, h, imageops::FilterType::CatmullRom)
            }
            Damga::Yazi(m, font) => {
                use ab_glyph::{Font, ScaleFont};
                let genis = |p: f32| {
                    let s = font.as_scaled(p);
                    let (mut x, mut once) = (0.0, None);
                    for c in m.chars() {
                        let g = s.glyph_id(c);
                        x += once.map_or(0.0, |o| s.kern(o, g)) + s.h_advance(g);
                        once = Some(g);
                    }
                    x
                };
                let p = (100.0 * en as f32 / genis(100.0).max(1.0)).min(boy as f32 * 0.9).max(6.0);
                let s = font.as_scaled(p);
                let g = (p / 22.0).max(1.0);
                let (w, h) = ((genis(p) + g * 3.0).ceil() as u32, (s.height() + g * 3.0).ceil() as u32);
                let mut golge = image::GrayImage::new(w, h);
                let mut on = image::GrayImage::new(w, h);
                let (mut x, mut once) = (g, None);
                for c in m.chars() {
                    let id = s.glyph_id(c);
                    x += once.map_or(0.0, |o| s.kern(o, id));
                    if let Some(o) = font.outline_glyph(id.with_scale_and_position(p, ab_glyph::point(x, g + s.ascent()))) {
                        let b = o.px_bounds();
                        o.draw(|px, py, a| {
                            let (px, py) = (px as i32 + b.min.x as i32, py as i32 + b.min.y as i32);
                            let yaz = |r: &mut image::GrayImage, px: i32, py: i32| {
                                if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                                    let n = r.get_pixel_mut(px as u32, py as u32);
                                    n.0[0] = n.0[0].max((a * 255.0) as u8);
                                }
                            };
                            yaz(&mut on, px, py);
                            yaz(&mut golge, px + g as i32, py + g as i32);
                        });
                    }
                    x += s.h_advance(id);
                    once = Some(id);
                }
                let golge = imageops::blur(&golge, g * 0.7);
                RgbaImage::from_fn(w, h, |x, y| {
                    let (a, k) = (on.get_pixel(x, y).0[0] as f32 / 255.0, golge.get_pixel(x, y).0[0] as f32 / 255.0 * 0.65);
                    let t = a + k * (1.0 - a);
                    let r = if t > 0.0 { (a / t * 255.0) as u8 } else { 0 };
                    Rgba([r, r, r, (t * 255.0) as u8])
                })
            }
        }
    }
    fn bas(&self, f: &mut Foto, a: &Ayar) {
        let en = (f.en * a.logo_boy / 100).max(8);
        let l = self.olc(en, (f.boy * 2 / 5).max(8));
        let pay = (f.en.min(f.boy) / 36).max(2);
        let yer = |k: u8, b: u32, l: u32| match k {
            0 => pay as i64,
            1 => (b as i64 - l as i64) / 2,
            _ => b as i64 - l as i64 - pay as i64,
        };
        let (x0, y0) = (yer(a.yer % 3, f.en, l.width()), yer(a.yer / 3, f.boy, l.height()));
        for (x, y, p) in l.enumerate_pixels() {
            let (x, y) = (x as i64 + x0, y as i64 + y0);
            if p.0[3] == 0 || x < 0 || y < 0 || x >= f.en as i64 || y >= f.boy as i64 {
                continue;
            }
            let i = (y as usize * f.en as usize + x as usize) * f.kat;
            let o = p.0[3] as u32 * a.logo_koyu / 100;
            for c in 0..3 {
                f.veri[i + c] = ((p.0[c] as u32 * o + f.veri[i + c] as u32 * (255 - o) + 127) / 255) as u8;
            }
            if f.kat == 4 {
                f.veri[i + 3] = f.veri[i + 3].max(o as u8);
            }
        }
    }
}

/// Küçültme ve bütün düzeltmeler.
pub fn uygula(f: &Foto, a: &Ayar, d: Option<&Damga>) -> Result<Foto, String> {
    let mut y = kucult(f, a.boy)?;
    if a.isik {
        isik(&mut y);
    }
    if a.renk {
        renk(&mut y);
    }
    if a.keskin {
        keskin(&mut y);
    }
    if let Some(d) = d {
        d.bas(&mut y, a);
    }
    Ok(y)
}

pub fn sikistir(f: Foto, a: &Ayar) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    if a.png {
        let mut p = image::codecs::png::PngEncoder::new(&mut b);
        if let Some(i) = f.icc {
            let _ = p.set_icc_profile(i);
        }
        let t: ExtendedColorType = if f.kat == 4 { ColorType::Rgba8 } else { ColorType::Rgb8 }.into();
        p.write_image(&f.veri, f.en, f.boy, t).map_err(|e| e.to_string())?;
        return Ok(b);
    }
    // JPG saydamlık tutmaz: saydam yerler beyaz olur.
    let veri = if f.kat == 4 {
        f.veri.chunks_exact(4).flat_map(|p| { let o = p[3] as u32; [0, 1, 2].map(|c| ((p[c] as u32 * o + 255 * (255 - o) + 127) / 255) as u8) }).collect()
    } else {
        f.veri
    };
    let (en, boy) = (u16::try_from(f.en).map_err(|e| e.to_string())?, u16::try_from(f.boy).map_err(|e| e.to_string())?);
    let mut j = jpeg_encoder::Encoder::new(&mut b, a.kalite.clamp(30, 100) as u8);
    j.set_sampling_factor(if a.kalite >= 90 { jpeg_encoder::SamplingFactor::F_1_1 } else { jpeg_encoder::SamplingFactor::F_2_2 });
    j.set_optimized_huffman_tables(true);
    if let Some(i) = &f.icc {
        let _ = j.add_icc_profile(i);
    }
    j.encode(&veri, en, boy, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Bozuk bir fotoğraf programı değil yalnız kendi işini durdurur.
pub fn dene<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("?".into()))
}

/// Fotoğrafı çevirip yazar; yazılan bayt sayısını verir. Var olan dosyanın üstüne asla yazmaz.
pub fn cevir(kaynak: &Path, hedef: &Path, a: &Ayar, d: Option<&Damga>) -> Result<u64, String> {
    let b = dene(|| sikistir(uygula(&oku(kaynak)?, a, d)?, a))?;
    let mut f = std::fs::File::create_new(hedef).map_err(|e| e.to_string())?;
    if let Err(e) = f.write_all(&b) {
        drop(f);
        let _ = std::fs::remove_file(hedef);
        return Err(e.to_string());
    }
    // Tarihe göre sıralama bozulmasın.
    if let Ok(t) = std::fs::metadata(kaynak).and_then(|m| m.modified()) {
        let _ = f.set_modified(t);
    }
    Ok(b.len() as u64)
}

/// Bütün fotoğrafların yeni adları; aynı ada düşenlere sıra eklenir.
pub fn adlar(kaynak: &[PathBuf], hedef: &Path, a: &Ayar) -> Vec<PathBuf> {
    let uz = if a.png { "png" } else { "jpg" };
    let kok: String = a.yeni_ad.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect();
    let kok = kok.trim().trim_end_matches('.').to_string();
    let hane = kaynak.len().to_string().len().max(3);
    let mut var = std::collections::HashSet::new();
    kaynak
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let ad = if kok.is_empty() { k.file_stem().map_or("foto".into(), |s| s.to_string_lossy().into_owned()) } else { format!("{kok} {:0hane$}", i + 1) };
            let mut y = hedef.join(format!("{ad}.{uz}"));
            let mut n = 2;
            while y.exists() || !var.insert(y.to_string_lossy().to_lowercase()) {
                y = hedef.join(format!("{ad} ({n}).{uz}"));
                n += 1;
            }
            y
        })
        .collect()
}

#[cfg(test)]
mod dene {
    use super::*;
    fn sahte(en: u32, boy: u32, kat: usize) -> Foto {
        let veri = (0..en * boy).flat_map(|i| { let v = 60 + (i % en * 90 / en) as u8; vec![v, v / 2 + 40, 70, 128][..kat].to_vec() }).collect();
        Foto { en, boy, kat, veri, icc: None }
    }
    #[test]
    fn olculer() {
        assert_eq!(olcu(4000, 3000, 1600), (1600, 1200));
        assert_eq!(olcu(3000, 4000, 1600), (1200, 1600));
        assert_eq!(olcu(800, 600, 1600), (800, 600));
        assert_eq!(olcu(5000, 1, 100), (100, 1));
        assert_eq!(olcu(4000, 3000, 0), (4000, 3000));
    }
    #[test]
    fn bastan_sona() {
        for kat in [3, 4] {
            for png in [false, true] {
                let a = Ayar { boy: 200, png, logo: Logo::Yazi, yazi: "Ğüzel İş".into(), ..Default::default() };
                let d = Damga::hazirla(&a, Path::new("")).unwrap();
                assert!(d.is_some());
                let y = uygula(&sahte(640, 400, kat), &a, d.as_ref()).unwrap();
                assert_eq!((y.en, y.boy, y.veri.len()), (200, 125, 200 * 125 * kat));
                let r = image::load_from_memory(&sikistir(y, &a).unwrap()).unwrap();
                assert_eq!((r.width(), r.height()), (200, 125));
                assert_eq!(r.color().has_alpha(), png && kat == 4);
            }
        }
    }
    #[test]
    fn isik_acar() {
        let mut f = sahte(300, 200, 3);
        let ort = |f: &Foto| f.veri.chunks(3).map(|p| parlak(p) as u64).sum::<u64>() / 60000;
        let once = ort(&f);
        isik(&mut f);
        assert!(ort(&f) > once + 10, "{once} {}", ort(&f));
    }
    #[test]
    fn cok_kucuk() {
        let a = Ayar { logo: Logo::Yazi, yazi: "x".into(), ..Default::default() };
        let d = Damga::hazirla(&a, Path::new("")).unwrap();
        for (e, b) in [(1, 1), (2, 50), (50, 2)] {
            sikistir(uygula(&sahte(e, b, 3), &a, d.as_ref()).unwrap(), &a).unwrap();
        }
    }
    #[test]
    fn ad_cakismasi() {
        let h = Path::new("Z:\\yok");
        let y = adlar(&["a\\1.jpg".into(), "b\\1.PNG".into(), "c\\2.jpg".into()], h, &Ayar::default());
        assert_eq!(y, [h.join("1.jpg"), h.join("1 (2).jpg"), h.join("2.jpg")]);
        let y = adlar(&["a.jpg".into(), "b.jpg".into()], h, &Ayar { yeni_ad: " Tatil: 2026. ".into(), png: true, ..Default::default() });
        assert_eq!(y, [h.join("Tatil 2026 001.png"), h.join("Tatil 2026 002.png")]);
    }
}
