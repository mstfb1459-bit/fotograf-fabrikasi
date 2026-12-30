#![windows_subsystem = "windows"]
//! Fotoğraf Fabrikası: yüzlerce fotoğrafı tek seferde küçültür, düzeltir, logo basar. Asıllara dokunmaz.

mod isle;

use corseus_ortak::{
    depo::{bitti, Depo, Is},
    dil::iki,
    dosya::{self, Neyi},
    egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Id, Key, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextureHandle, Ui, UiBuilder, WidgetInfo, WidgetType},
    ikif, image,
    kabuk::{self, Bilgi, Kabuk, Uygulama},
    resim::{self, Durum, Kucukler},
    tema::{self, ikon, kalin, yazi, Tur},
    ton,
};
use isle::{Ayar, Damga, Logo};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
        Arc, Mutex,
    },
};

static BILGI: Bilgi = Bilgi {
    kimlik: "FotografFabrikasi",
    ad: ("Fotoğraf Fabrikası", "Photo Factory"),
    surum: env!("CARGO_PKG_VERSION"),
    simge: include_bytes!(concat!(env!("OUT_DIR"), "/simge64.rgba")),
    takim: [0xE8EDF0, 0xF3F6F8, 0xFFFFFF, 0xDCE5E9, 0xBCCBD2, 0x14242B, 0x4C606A, 0x0F7F90, 0x0F7F90, 0x0C6A79, 0x0A4C58],
    boy: [1120.0, 780.0],
    en_az: [980.0, 640.0],
    tepsili: false,
    yazilar: &[],
};

#[derive(Clone)]
struct Kare {
    yol: PathBuf,
    boyut: u64,
    olcu: (u32, u32),
    /// Çevrilemediyse nedeni.
    hata: bool,
}
struct Bakis {
    yol: PathBuf,
    asil: Arc<isle::Foto>,
    once: TextureHandle,
}
struct Sonuc {
    klasor: PathBuf,
    tamam: usize,
    olmayan: Vec<PathBuf>,
    once: u64,
    sonra: u64,
    durdu: bool,
    /// Klasör açılamadıysa nedeni.
    hata: Option<String>,
}
type Anahtar = (PathBuf, Ayar, u32);

struct Program {
    d: Depo<Ayar>,
    logo: PathBuf,
    /// Logo her değiştiğinde artar; önizleme yenilensin diye.
    logo_no: u32,
    kareler: Vec<Kare>,
    secili: usize,
    kucuk: Kucukler,
    secilen: Option<Is<Vec<PathBuf>>>,
    logo_secilen: Option<Is<Vec<PathBuf>>>,
    yer_secilen: Option<Is<Vec<PathBuf>>>,
    toplanan: Option<Is<Vec<Kare>>>,
    bekleyen: Vec<PathBuf>,
    bakis: Option<Bakis>,
    acilan: Option<Is<(PathBuf, Result<isle::Foto, String>)>>,
    acilmaz: Option<PathBuf>,
    sonra: Option<(Anahtar, TextureHandle)>,
    islenen: Option<Is<(Anahtar, Result<image::RgbImage, String>)>>,
    tahmin: Option<(Ayar, u32, usize, u64)>,
    tahminci: Option<Is<(Ayar, u32, usize, Option<u64>)>>,
    degisti: f64,
    son_ayar: Ayar,
    bolme: f32,
    isler: Option<Is<Sonuc>>,
    biten: Option<Sonuc>,
    geri: Vec<Kare>,
    kaydir: bool,
}

fn main() {
    kabuk::calistir(&BILGI, |k| {
        let d: Depo<Ayar> = Depo::ac(k.veri.join("secim.json"));
        Program {
            son_ayar: d.clone(),
            d,
            logo: k.veri.join("logo.png"),
            logo_no: 0,
            kareler: vec![],
            secili: 0,
            kucuk: Kucukler::yeni(&k.ctx, 240),
            secilen: None,
            logo_secilen: None,
            yer_secilen: None,
            toplanan: None,
            bekleyen: vec![],
            bakis: None,
            acilan: None,
            acilmaz: None,
            sonra: None,
            islenen: None,
            tahmin: None,
            tahminci: None,
            degisti: 0.0,
            bolme: 0.5,
            isler: None,
            biten: None,
            geri: vec![],
            kaydir: false,
        }
    });
}

/// Yeni klasörün adı (iki dilde).
const CIKTI: [&str; 2] = ["Fabrikadan çıkanlar", "Factory output"];
const YERLER: [(&str, &str); 9] = [
    ("sol üstte", "top left"),
    ("üstte", "top"),
    ("sağ üstte", "top right"),
    ("solda", "left"),
    ("ortada", "centre"),
    ("sağda", "right"),
    ("sol altta", "bottom left"),
    ("altta", "bottom"),
    ("sağ altta", "bottom right"),
];

/// Bütün fotoğrafları birkaç çekirdekte birden çevirir.
fn uret(kareler: Vec<Kare>, a: Ayar, logo: PathBuf, pay: &corseus_ortak::depo::Pay) -> Sonuc {
    let yollar: Vec<PathBuf> = kareler.iter().map(|k| k.yol.clone()).collect();
    pay.toplam(yollar.len() as u64);
    let klasor = a.klasor.clone().unwrap_or_else(|| dosya::benzersiz(&yollar[0].parent().unwrap_or(Path::new("")).join(iki(CIKTI[0], CIKTI[1]))));
    let mut s = Sonuc { klasor: klasor.clone(), tamam: 0, olmayan: vec![], once: 0, sonra: 0, durdu: false, hata: None };
    let damga = match std::fs::create_dir_all(&klasor).map_err(|e| e.to_string()).and_then(|_| Damga::hazirla(&a, &logo)) {
        Ok(d) => d,
        Err(e) => {
            s.hata = Some(e);
            return s;
        }
    };
    let hedef = isle::adlar(&yollar, &klasor, &a);
    let (sira, sonra, once, tamam) = (AtomicUsize::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicUsize::new(0));
    let olmayan = Mutex::new(vec![]);
    let isci = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 4);
    std::thread::scope(|t| {
        for _ in 0..isci {
            t.spawn(|| loop {
                let i = sira.fetch_add(1, Relaxed);
                if i >= yollar.len() || pay.durdu() {
                    return;
                }
                match isle::cevir(&yollar[i], &hedef[i], &a, damga.as_ref()) {
                    Ok(b) => {
                        sonra.fetch_add(b, Relaxed);
                        once.fetch_add(kareler[i].boyut, Relaxed);
                        tamam.fetch_add(1, Relaxed);
                    }
                    Err(_) => olmayan.lock().unwrap().push(yollar[i].clone()),
                }
                pay.ekle(1);
            });
        }
    });
    s.tamam = tamam.into_inner();
    s.once = once.into_inner();
    s.sonra = sonra.into_inner();
    s.olmayan = olmayan.into_inner().unwrap();
    s.durdu = pay.durdu() && s.tamam + s.olmayan.len() < yollar.len();
    // Hiçbir şey çıkmadıysa boş klasör bırakma (dolu klasör zaten silinmez).
    if s.tamam == 0 && a.klasor.is_none() {
        let _ = std::fs::remove_dir(&klasor);
    }
    s
}

/// Dört örnek fotoğrafı gerçekten çevirip toplam boyutu kestirir.
fn kestir(kareler: Vec<Kare>, a: &Ayar, logo: &Path, pay: &corseus_ortak::depo::Pay) -> Option<u64> {
    let d = Damga::hazirla(a, logo).ok()?;
    let nokta = |k: &Kare| {
        let (e, b) = isle::olcu(k.olcu.0, k.olcu.1, a.boy);
        e as u64 * b as u64
    };
    let iyi: Vec<&Kare> = kareler.iter().filter(|k| k.olcu.0 > 0).collect();
    let n = iyi.len().min(4);
    let (mut bayt, mut nk) = (0u64, 0u64);
    for i in 0..n {
        if pay.durdu() {
            return None;
        }
        let k = iyi[(2 * i + 1) * iyi.len() / (2 * n)];
        if let Ok(b) = isle::dene(|| isle::sikistir(isle::uygula(&isle::oku(&k.yol)?, a, d.as_ref())?, a)) {
            bayt += b.len() as u64;
            nk += nokta(k);
        }
    }
    (nk > 0).then(|| (iyi.iter().map(|k| nokta(k)).sum::<u64>() as f64 * bayt as f64 / nk as f64) as u64)
}

impl Program {
    fn topla(&mut self, y: Vec<PathBuf>, k: &Kabuk) {
        self.bekleyen.extend(y);
        if self.toplanan.is_none() && !self.bekleyen.is_empty() {
            let y = std::mem::take(&mut self.bekleyen);
            self.toplanan = Some(Is::basla(&k.ctx, move |_| {
                // Aynı klasör yeniden seçilince önceki çıktılar listeye karışmasın.
                let cikti = |p: &Path| p.parent().and_then(|k| k.file_name()).is_some_and(|k| CIKTI.iter().any(|c| k.to_string_lossy().starts_with(c))) && !y.iter().any(|s| s == p || p.parent() == Some(s));
                dosya::topla(&y, resim::UZANTILAR)
                    .into_iter()
                    .filter(|p| !cikti(p))
                    .map(|yol| {
                        let olcu = image::ImageReader::open(&yol).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.into_dimensions().ok()).unwrap_or((0, 0));
                        Kare { boyut: std::fs::metadata(&yol).map_or(0, |m| m.len()), yol, olcu, hata: false }
                    })
                    .collect()
            }));
        }
    }
    fn cikar(&mut self, i: usize) {
        if i < self.kareler.len() {
            self.kareler.remove(i);
            if self.secili > i || self.secili >= self.kareler.len() {
                self.secili = self.secili.saturating_sub(1);
            }
            self.biten = None;
        }
    }
    /// Önizleme ve boyut tahmini: hep en son ayarın sonucu gösterilir.
    fn hazirla(&mut self, k: &mut Kabuk) {
        let simdi = k.ctx.input(|i| i.time);
        if self.son_ayar != *self.d {
            self.son_ayar = self.d.clone();
            self.degisti = simdi;
            self.biten = None;
            if let Some(t) = &self.tahminci {
                t.pay.dursun();
            }
        }
        if let Some((yol, r)) = bitti(&mut self.acilan, &k.ctx) {
            match r {
                Ok(f) => {
                    let doku = resim::doku(&k.ctx, "once", &cevrik(&f));
                    self.bakis = Some(Bakis { yol, asil: Arc::new(f), once: doku });
                }
                Err(_) => self.acilmaz = Some(yol),
            }
        }
        if let Some((a, r)) = bitti(&mut self.islenen, &k.ctx) {
            match r {
                Ok(r) => self.sonra = Some((a, resim::doku(&k.ctx, "sonra", &image::DynamicImage::ImageRgb8(r)))),
                Err(_) => self.acilmaz = Some(a.0),
            }
        }
        if let Some((a, l, n, b)) = bitti(&mut self.tahminci, &k.ctx) {
            if let Some(b) = b {
                self.tahmin = Some((a, l, n, b));
            }
        }
        if self.isler.is_some() {
            return;
        }
        let Some(kare) = self.kareler.get(self.secili) else {
            (self.bakis, self.sonra) = (None, None);
            return;
        };
        if self.acilmaz.as_ref() == Some(&kare.yol) {
            return;
        }
        if self.bakis.as_ref().map_or(true, |b| b.yol != kare.yol) {
            if self.acilan.is_none() {
                let y = kare.yol.clone();
                self.acilan = Some(Is::basla(&k.ctx, move |_| {
                    let r = isle::dene(|| isle::kucult(&isle::oku(&y)?, 1600));
                    (y, r)
                }));
            }
            return;
        }
        let a: Anahtar = (kare.yol.clone(), self.d.clone(), self.logo_no);
        if self.sonra.as_ref().map_or(true, |s| s.0 != a) {
            if self.islenen.is_none() {
                let (asil, logo) = (self.bakis.as_ref().unwrap().asil.clone(), self.logo.clone());
                self.islenen = Some(Is::basla(&k.ctx, move |_| {
                    let r = isle::dene(|| {
                        let d = Damga::hazirla(&a.1, &logo).unwrap_or(None);
                        let b = isle::sikistir(isle::uygula(&asil, &a.1, d.as_ref())?, &a.1)?;
                        Ok(image::load_from_memory(&b).map_err(|e| e.to_string())?.into_rgb8())
                    });
                    (a, r)
                }));
            }
            return;
        }
        // Ayarla oynanırken boşuna hesap yapma.
        let eski = self.tahmin.as_ref().map_or(true, |t| t.0 != *self.d || t.1 != self.logo_no || t.2 != self.kareler.len());
        if eski && self.tahminci.is_none() && self.toplanan.is_none() {
            if simdi - self.degisti < 0.6 {
                k.ctx.request_repaint_after(std::time::Duration::from_millis(200));
                return;
            }
            let (kr, a, l, logo) = (self.kareler.clone(), self.d.clone(), self.logo_no, self.logo.clone());
            self.tahminci = Some(Is::basla(&k.ctx, move |p| {
                let n = kr.len();
                let b = kestir(kr, &a, &logo, p);
                (a, l, n, b)
            }));
        }
    }
    fn basla(&mut self, k: &Kabuk) {
        if self.kareler.is_empty() || self.isler.is_some() {
            return;
        }
        self.d.simdi();
        self.biten = None;
        for k in &mut self.kareler {
            k.hata = false;
        }
        let (kr, a, l) = (self.kareler.clone(), self.d.clone(), self.logo.clone());
        self.isler = Some(Is::basla(&k.ctx, move |p| uret(kr, a, l, p)));
    }

    /// Bölünmüş fotoğraf: solda asıl, sağda yeni; çizgi sürüklenir.
    fn karsilastir(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, ton::renk(0x172226));
        let acik = Color32::from_rgb(200, 214, 220);
        let kare = self.kareler.get(self.secili);
        let Some(b) = self.bakis.as_ref().filter(|b| kare.is_some_and(|k| k.yol == b.yol)) else {
            let olmaz = kare.is_some_and(|k| self.acilmaz.as_ref() == Some(&k.yol));
            p.text(r.center(), Align2::CENTER_CENTER, if olmaz { iki("Bu fotoğraf açılamadı.", "This photo could not be opened.") } else { iki("Açılıyor…", "Opening…") }, yazi(16.0), acik);
            return;
        };
        let kutu = resim::ciz(&p, r, &b.once, false, 0.0);
        // Az önceki ayarın sonucu, yenisi gelene kadar ekranda kalır; başka fotoğrafınki kalmaz.
        let sonra = self.sonra.as_ref().filter(|s| s.0 .0 == b.yol);
        let y = ui.interact(r, Id::new("bolme"), Sense::click_and_drag());
        y.widget_info(|| WidgetInfo::slider(true, self.bolme as f64, iki("Önce ve sonra çizgisi", "Before and after line")));
        if let Some(f) = y.interact_pointer_pos() {
            self.bolme = ((f.x - kutu.left()) / kutu.width()).clamp(0.0, 1.0);
        }
        if y.hovered() || y.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let x = kutu.left() + kutu.width() * self.bolme;
        if let Some(s) = sonra {
            let sag = Rect::from_min_max(pos2(x, kutu.top()), kutu.max);
            p.with_clip_rect(sag.intersect(r)).image(s.1.id(), kutu, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        p.vline(x, kutu.y_range(), Stroke::new(3.0_f32, Color32::WHITE));
        let c = pos2(x, kutu.center().y);
        p.circle_filled(c, 17.0, Color32::WHITE);
        for (i, s) in [(-6.0, ikon::SOL), (6.0, ikon::SAG)] {
            p.text(c + vec2(i, 0.0), Align2::CENTER_CENTER, s, tema::simge_yazi(10.0), ton::renk(0x14242B));
        }
        let etiket = |sol: bool, ust: String| {
            let g = p.layout_no_wrap(ust, kalin(13.5), Color32::WHITE);
            let b = g.size() + vec2(20.0, 10.0);
            let k = if sol { Rect::from_min_size(r.left_top() + vec2(12.0, 12.0), b) } else { Rect::from_min_size(pos2(r.right() - 12.0 - b.x, r.top() + 12.0), b) };
            if (sol && k.right() < x.max(kutu.left() + 4.0)) || (!sol && k.left() > x.min(kutu.right() - 4.0)) {
                p.rect_filled(k, 6.0, Color32::from_black_alpha(165));
                p.galley(k.min + vec2(10.0, 5.0), g, Color32::WHITE);
            }
        };
        let (e, by) = kare.map_or((0, 0), |k| k.olcu);
        // Telefonun yan yatmış kaydı ekranda dik görünür: ölçü de öyle yazılır.
        let (e, by) = if (e > by) != (b.asil.en > b.asil.boy) { (by, e) } else { (e, by) };
        let y = isle::olcu(e, by, self.d.boy);
        etiket(true, format!("{}   {} × {}", iki("Önce", "Before"), e, by));
        if sonra.is_some() {
            etiket(false, format!("{}   {} × {}", iki("Sonra", "After"), y.0, y.1));
        }
    }

    fn serit(&mut self, ui: &mut Ui, k: &mut Kabuk, r: Rect) {
        ui.painter().rect_filled(r, 0.0, ton::kart2());
        let ic = r.shrink2(vec2(16.0, 9.0));
        let sag = Rect::from_min_max(pos2(ic.right() - 150.0, ic.top()), ic.max);
        let sol = Rect::from_min_max(ic.min, pos2(ic.left() + 122.0, ic.bottom()));
        let mesgul = self.isler.is_some();
        ui.allocate_new_ui(UiBuilder::new().max_rect(sol), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_enabled_ui(!mesgul && self.secilen.is_none(), |ui| {
                if tema::dugme(ui, ikon::EKLE, iki("Fotoğraf", "Photos"), Tur::Yan, 32.0, 116.0).clicked() {
                    self.secilen = Some(k.sec(iki("Fotoğraf seç", "Choose photos"), (iki("Fotoğraflar", "Photos"), resim::SUZGEC), Neyi::Coklu));
                }
                if tema::dugme(ui, ikon::EKLE, iki("Klasör", "Folder"), Tur::Yan, 32.0, 116.0).clicked() {
                    self.secilen = Some(k.sec(iki("Klasör seç", "Choose a folder"), ("", ""), Neyi::Klasor));
                }
            });
        });
        ui.allocate_new_ui(UiBuilder::new().max_rect(sag).layout(Layout::top_down(Align::Max)), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let n = self.kareler.len();
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    k.ayar_dugmesi(ui, 32.0);
                    let s = if n == 1 { "" } else { "s" };
                    ui.label(RichText::new(ikif!("{n} fotoğraf", "{n} photo{s}")).font(kalin(14.0)));
                });
            });
            ui.add_enabled_ui(!mesgul && n > 0, |ui| {
                if tema::dugme(ui, "", iki("Listeyi boşalt", "Clear list"), Tur::Sade, 32.0, 0.0).clicked() {
                    self.geri = std::mem::take(&mut self.kareler);
                    self.secili = 0;
                    self.biten = None;
                    k.soyle_dugme(iki("Liste boşaldı. Fotoğrafların yerinde duruyor.", "List cleared. Your photos are untouched."), iki("Geri al", "Undo"), 1);
                }
            });
        });
        let orta = Rect::from_min_max(pos2(sol.right() + 8.0, ic.top()), pos2(sag.left() - 10.0, ic.bottom()));
        ui.allocate_new_ui(UiBuilder::new().max_rect(orta), |ui| {
            ui.style_mut().always_scroll_the_only_direction = true;
            let (en, boy, ara) = (92.0, 62.0, 8.0);
            let mut sil = None;
            ScrollArea::horizontal().id_salt("serit").auto_shrink([false, false]).show_viewport(ui, |ui, gor| {
                let n = self.kareler.len();
                ui.set_width(n as f32 * (en + ara));
                ui.set_height(boy + 4.0);
                let o = ui.min_rect().left_top();
                let yeri = |i: usize| Rect::from_min_size(o + vec2(i as f32 * (en + ara) + 2.0, 2.0), vec2(en, boy));
                if std::mem::take(&mut self.kaydir) {
                    ui.scroll_to_rect(yeri(self.secili), None);
                }
                let ilk = (gor.left() / (en + ara)).floor().max(0.0) as usize;
                let son = ((gor.right() / (en + ara)).ceil() as usize).min(n);
                for i in ilk..son {
                    let kr = &self.kareler[i];
                    let y = yeri(i);
                    let c = ui.interact(y, Id::new(("kare", &kr.yol)), Sense::click());
                    let ad = dosya::ad(&kr.yol);
                    c.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, i == self.secili, &ad));
                    let p = ui.painter();
                    p.rect_filled(y, 5.0, ton::kenar());
                    match self.kucuk.al(ui.ctx(), &kr.yol, 160) {
                        Durum::Hazir(t) => {
                            resim::ciz(p, y, t, true, 5.0);
                        }
                        Durum::Olmadi => {
                            p.text(y.center(), Align2::CENTER_CENTER, iki("açılmadı", "unreadable"), yazi(12.0), ton::yazi());
                        }
                        Durum::Bekliyor => {}
                    }
                    if kr.hata {
                        p.rect_filled(y, 5.0, Color32::from_rgba_unmultiplied(190, 30, 30, 150));
                        p.text(y.center(), Align2::CENTER_CENTER, iki("çevrilemedi", "failed"), kalin(12.5), Color32::WHITE);
                    }
                    if i == self.secili {
                        p.rect_stroke(y, 5.0, Stroke::new(3.0_f32, ton::bakir()));
                    }
                    if c.clicked() {
                        self.secili = i;
                    }
                    let q = Rect::from_center_size(y.right_top() + vec2(-12.0, 12.0), vec2(20.0, 20.0));
                    if !mesgul && ui.rect_contains_pointer(y) {
                        let x = ui.interact(q, Id::new(("cikar", &kr.yol)), Sense::click());
                        x.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, ikif!("Listeden çıkar: {ad}", "Remove from list: {ad}")));
                        ui.painter().circle_filled(q.center(), 10.0, if x.hovered() { ton::renk(0xB3261E) } else { Color32::from_black_alpha(190) });
                        ui.painter().text(q.center(), Align2::CENTER_CENTER, ikon::KAPAT, tema::simge_yazi(9.0), Color32::WHITE);
                        if x.clicked() {
                            sil = Some(i);
                        }
                    }
                    c.on_hover_text(ad);
                }
            });
            if let Some(i) = sil {
                self.cikar(i);
            }
        });
    }

    fn secenekler(&mut self, ui: &mut Ui, k: &mut Kabuk, r: Rect) {
        let mut a = self.d.clone();
        let ic = r.shrink2(vec2(18.0, 12.0));
        // Kenar sütunlar içlerine göre, ortadaki kalan yere göre.
        let bol = [0.0, 324.0, ic.width() - 336.0, ic.width() + 24.0];
        let en = |i: usize| bol[i + 1] - bol[i] - 24.0;
        let sutun = |i: usize| Rect::from_min_size(ic.min + vec2(bol[i], 0.0), vec2(en(i), ic.height()));
        for i in 1..3 {
            ui.painter().vline(sutun(i).left() - 12.0, ic.y_range(), Stroke::new(1.0_f32, ton::kenar()));
        }
        let ad = |ui: &mut Ui, m: &str| {
            ui.label(RichText::new(m).font(kalin(15.0)));
        };
        ui.allocate_new_ui(UiBuilder::new().max_rect(sutun(0)), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
            ad(ui, iki("Uzun kenar", "Longest side"));
            ui.horizontal(|ui| {
                for (b, m) in [(0, iki("Aynı", "Same")), (2400, "2400"), (1600, "1600"), (1080, "1080"), (800, "800")] {
                    if kabuk::cip(ui, m, a.boy == b, 30.0).clicked() {
                        a.boy = b;
                    }
                }
            });
            ui.horizontal(|ui| {
                for (p, m) in [(false, "JPG"), (true, "PNG")] {
                    if kabuk::cip(ui, m, a.png == p, 30.0).clicked() {
                        a.png = p;
                    }
                }
                ui.add_space(6.0);
                if a.png {
                    ui.label(RichText::new(iki("Kayıpsız, büyük dosya", "Lossless, larger file")).font(yazi(13.5)).color(ton::sonuk()));
                } else {
                    surgu(ui, &mut a.kalite, 40, 98, iki("Kalite", "Quality"));
                }
            });
        });
        ui.allocate_new_ui(UiBuilder::new().max_rect(sutun(1)), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
            ad(ui, iki("Düzelt", "Improve"));
            ui.horizontal(|ui| {
                for (d, m) in [(&mut a.isik, iki("Işık", "Light")), (&mut a.renk, iki("Renk", "Colour")), (&mut a.keskin, iki("Keskinlik", "Sharpness"))] {
                    if kabuk::cip(ui, m, *d, 30.0).clicked() {
                        *d = !*d;
                    }
                }
            });
            let y = tema::kutu(ui, Id::new("yeni_ad"), &mut a.yeni_ad, iki("Yeni ad (boşsa aynı kalır)", "New name (empty keeps the old)"), en(1), 60);
            y.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, iki("Yeni ad", "New name")));
        });
        ui.allocate_new_ui(UiBuilder::new().max_rect(sutun(2)), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
            ui.spacing_mut().interact_size.y = 30.0;
            let (bas, en) = (ui.min_rect().left_top(), en(2));
            ad(ui, "Logo");
            let genis = en - if a.logo == Logo::Yok { 0.0 } else { 106.0 };
            ui.horizontal(|ui| {
                for (l, m) in [(Logo::Yok, iki("Yok", "None")), (Logo::Resim, iki("Resim", "Picture")), (Logo::Yazi, iki("Yazı", "Text"))] {
                    if kabuk::cip(ui, m, a.logo == l, 30.0).clicked() {
                        a.logo = l;
                        if l == Logo::Resim && !self.logo.is_file() && self.logo_secilen.is_none() {
                            self.logo_secilen = Some(k.sec(iki("Logo seç", "Choose a logo"), (iki("Resimler", "Pictures"), resim::SUZGEC), Neyi::Tek));
                        }
                    }
                }
            });
            match a.logo {
                Logo::Yok => {
                    ui.label(RichText::new(iki("İstersen köşeye logonu ya da adını basar.", "Can stamp your logo or name in a corner.")).font(yazi(13.5)).color(ton::sonuk()));
                }
                Logo::Resim => {
                    let m = if self.logo.is_file() { iki("Logoyu değiştir", "Change logo") } else { iki("Logo seç", "Choose logo") };
                    ui.add_enabled_ui(self.logo_secilen.is_none(), |ui| {
                        if tema::dugme(ui, "", m, Tur::Yan, 32.0, genis.min(200.0)).clicked() {
                            self.logo_secilen = Some(k.sec(iki("Logo seç", "Choose a logo"), (iki("Resimler", "Pictures"), resim::SUZGEC), Neyi::Tek));
                        }
                    });
                }
                Logo::Yazi => {
                    tema::kutu(ui, Id::new("logo_yazi"), &mut a.yazi, iki("Adın ya da siten", "Your name or site"), genis, 60).widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, iki("Logo yazısı", "Logo text")));
                }
            }
            if a.logo != Logo::Yok {
                ui.horizontal(|ui| {
                    surgu(ui, &mut a.logo_boy, 5, 60, iki("Boy", "Size"));
                    ui.add_space(4.0);
                    surgu(ui, &mut a.logo_koyu, 10, 100, iki("Güç", "Strength"));
                });
                // Küçük fotoğraf üzerinde dokuz yer.
                let t = Rect::from_min_size(pos2(bas.x + en - 94.0, bas.y + 4.0), vec2(94.0, 68.0));
                ui.painter().rect(t, 5.0, ton::kart(), Stroke::new(1.0_f32, ton::kenar()));
                for i in 0..9u8 {
                    let c = Rect::from_min_size(t.min + vec2((i % 3) as f32 * 30.0 + 3.0, (i / 3) as f32 * 21.6 + 2.0), vec2(28.0, 20.0));
                    let q = ui.interact(c, Id::new(("yer", i)), Sense::click());
                    let m = iki(YERLER[i as usize].0, YERLER[i as usize].1);
                    q.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, a.yer == i, ikif!("Logo {m}", "Logo {m}")));
                    let dolu = a.yer == i;
                    ui.painter().rect_filled(c.shrink(if dolu { 2.0 } else { 6.0 }), 3.0, if dolu { ton::bakir() } else if q.hovered() { ton::sonuk() } else { ton::kenar() });
                    if q.clicked() {
                        a.yer = i;
                        // Logo "sonra" tarafında görünsün.
                        self.bolme = self.bolme.min([0.04, 0.25, 0.5][i as usize % 3]);
                    }
                    q.on_hover_text(m);
                }
            }
        });
        if a != *self.d {
            *self.d.yaz() = a;
        }
    }

    fn alt(&mut self, ui: &mut Ui, k: &mut Kabuk, r: Rect) {
        ui.painter().rect_filled(r, 0.0, ton::yan());
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0_f32, ton::kenar()));
        let ic = r.shrink2(vec2(18.0, 11.0));
        let n = self.kareler.len();
        let once: u64 = self.kareler.iter().map(|k| k.boyut).sum();
        let sag = Rect::from_min_max(pos2(ic.right() - 270.0, ic.top()), ic.max);
        let sol = Rect::from_min_max(ic.min, pos2(sag.left() - 16.0, ic.bottom()));
        let satir = |ui: &mut Ui, m: String, a: String| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(RichText::new(m).font(kalin(16.0))).truncate());
            ui.add(egui::Label::new(RichText::new(a).font(yazi(14.0)).color(ton::sonuk())).truncate());
        };
        if let Some(i) = &self.isler {
            let (y, t) = (i.pay.yapilan.load(Relaxed), n);
            ui.allocate_new_ui(UiBuilder::new().max_rect(sol), |ui| {
                ui.label(RichText::new(ikif!("{y} / {t} fotoğraf hazır", "{y} of {t} photos ready")).font(kalin(16.0)));
                ui.add_space(5.0);
                kabuk::ilerleme(ui, sol.width() - 8.0, i.pay.oran());
            });
            let durdu = i.pay.durdu();
            ui.allocate_new_ui(UiBuilder::new().max_rect(sag), |ui| {
                ui.add_enabled_ui(!durdu, |ui| {
                    if tema::dugme(ui, ikon::KAPAT, if durdu { iki("Duruyor…", "Stopping…") } else { iki("Durdur", "Stop") }, Tur::Yan, 44.0, 270.0).clicked() {
                        i.pay.dursun();
                    }
                });
            });
            return;
        }
        let mut ac = false;
        ui.allocate_new_ui(UiBuilder::new().max_rect(sol), |ui| {
            if let Some(b) = &self.biten {
                let (t, o) = (b.tamam, b.olmayan.len());
                let s = if t == 1 { "" } else { "s" };
                let ek = if o > 0 { ikif!(" · {o} tanesi çevrilemedi", " · {o} failed") } else { String::new() };
                let (x, z) = (dosya::boyut(b.once), dosya::boyut(b.sonra));
                ui.horizontal(|ui| {
                    if t > 0 {
                        ac = tema::dugme(ui, "", iki("Klasörü aç", "Open folder"), Tur::Yan, 44.0, 130.0).clicked();
                        ui.add_space(6.0);
                    }
                    ui.vertical(|ui| satir(ui, ikif!("{t} fotoğraf hazır{ek}", "{t} photo{s} ready{ek}"), if t > 0 { ikif!("{x} yerine {z} oldu", "{z} instead of {x}") } else { iki("Yeni dosya yazılmadı.", "No new file was written.").into() }));
                });
                return;
            }
            let a = &self.d;
            let boy = if a.boy == 0 { iki("Aynı boy", "Same size").to_string() } else { let b = a.boy; ikif!("{b} piksel", "{b} pixels") };
            let bic = if a.png { "PNG".to_string() } else { let q = a.kalite; ikif!("JPG %{q}", "JPG {q}%") };
            let mut m = format!("{boy} · {bic}");
            let yer = iki(YERLER[a.yer as usize].0, YERLER[a.yer as usize].1);
            if (a.logo == Logo::Resim && self.logo.is_file()) || (a.logo == Logo::Yazi && !a.yazi.trim().is_empty()) {
                m += &ikif!(" · logo {yer}", " · logo {yer}");
            }
            let o = dosya::boyut(once);
            let alt = match &self.tahmin {
                Some(t) if t.0 == **a && t.1 == self.logo_no && t.2 == n => {
                    let s = dosya::boyut(t.3);
                    ikif!("{o} yerine yaklaşık {s} olacak", "About {s} instead of {o}")
                }
                _ => ikif!("Şimdi {o}, yeni boyut hesaplanıyor…", "Now {o}, working out the new size…"),
            };
            satir(ui, m, alt);
        });
        if ac {
            if let Some(b) = &self.biten {
                dosya::ac(&b.klasor);
            }
        }
        ui.allocate_new_ui(UiBuilder::new().max_rect(sag), |ui| {
            let s = if n == 1 { "" } else { "s" };
            if tema::dugme(ui, "", &ikif!("{n} fotoğrafı çevir", "Convert {n} photo{s}"), Tur::Ana, 44.0, 270.0).clicked() {
                self.basla(k);
            }
        });
    }

    fn karsilama(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let r = ui.max_rect();
        ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(pos2(r.right() - 60.0, r.top() + 12.0), vec2(44.0, 40.0))), |ui| k.ayar_dugmesi(ui, 36.0));
        // Yarısı soluk, yarısı canlı bir manzara: programın ne yaptığını tek bakışta anlatır.
        let b = vec2(420.0, 220.0f32.min(r.height() * 0.4));
        let m = Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * 0.34), b);
        manzara(ui.painter(), m);
        let alt = Rect::from_min_max(pos2(r.left() + 40.0, m.bottom() + 26.0), pos2(r.right() - 40.0, r.bottom()));
        ui.allocate_new_ui(UiBuilder::new().max_rect(alt).layout(Layout::top_down(Align::Center)), |ui| {
            if self.toplanan.is_some() {
                ui.label(RichText::new(iki("Fotoğraflar okunuyor…", "Reading the photos…")).font(kalin(22.0)));
                return;
            }
            ui.label(RichText::new(iki("Fotoğraflarını ya da klasörünü buraya bırak", "Drop your photos or a folder here")).font(kalin(22.0)));
            ui.add_space(4.0);
            ui.label(RichText::new(iki("Hepsi birden küçülür, düzelir, istersen logon basılır. Asılları olduğu gibi kalır.", "All of them are resized and improved, with your logo if you like. The originals stay as they are.")).font(yazi(14.5)).color(ton::sonuk()));
            ui.add_space(18.0);
            ui.add_enabled_ui(self.secilen.is_none(), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 390.0).max(0.0) / 2.0);
                    if tema::dugme(ui, ikon::EKLE, iki("Fotoğraf seç", "Choose photos"), Tur::Ana, 44.0, 190.0).clicked() {
                        self.secilen = Some(k.sec(iki("Fotoğraf seç", "Choose photos"), (iki("Fotoğraflar", "Photos"), resim::SUZGEC), Neyi::Coklu));
                    }
                    ui.add_space(2.0);
                    if tema::dugme(ui, ikon::EKLE, iki("Klasör seç", "Choose a folder"), Tur::Yan, 44.0, 190.0).clicked() {
                        self.secilen = Some(k.sec(iki("Klasör seç", "Choose a folder"), ("", ""), Neyi::Klasor));
                    }
                });
            });
        });
    }
}

fn cevrik(f: &isle::Foto) -> image::DynamicImage {
    if f.kat == 4 {
        image::RgbaImage::from_raw(f.en, f.boy, f.veri.clone()).map(image::DynamicImage::ImageRgba8)
    } else {
        image::RgbImage::from_raw(f.en, f.boy, f.veri.clone()).map(image::DynamicImage::ImageRgb8)
    }
    .unwrap_or_default()
}

/// Adı, kaydırağı ve sayısı bir arada dar sürgü.
fn surgu(ui: &mut Ui, d: &mut u32, alt: u32, ust: u32, ad: &str) {
    ui.label(RichText::new(ad).font(yazi(13.5)));
    let (r, y) = ui.allocate_exact_size(vec2(74.0, 28.0), Sense::click_and_drag());
    y.widget_info(|| WidgetInfo::slider(true, *d as f64, ad));
    if let Some(p) = y.interact_pointer_pos() {
        *d = (alt as f32 + ((p.x - r.left() - 7.0) / (r.width() - 14.0)).clamp(0.0, 1.0) * (ust - alt) as f32).round() as u32;
    }
    if y.clicked() || y.drag_started() {
        y.request_focus();
    }
    if y.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(y.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (s, g) = ui.input(|i| (i.num_presses(Key::ArrowRight), i.num_presses(Key::ArrowLeft)));
        *d = (*d + s as u32).saturating_sub(g as u32).clamp(alt, ust);
    }
    let x = r.left() + 7.0 + (r.width() - 14.0) * (*d - alt) as f32 / (ust - alt) as f32;
    let p = ui.painter();
    let cy = r.center().y;
    p.line_segment([pos2(r.left() + 7.0, cy), pos2(r.right() - 7.0, cy)], Stroke::new(4.0_f32, ton::kenar()));
    p.line_segment([pos2(r.left() + 7.0, cy), pos2(x, cy)], Stroke::new(4.0_f32, ton::bakir()));
    if y.has_focus() {
        p.circle_stroke(pos2(x, cy), 10.0, Stroke::new(2.0_f32, ton::parlama()));
    }
    p.circle_filled(pos2(x, cy), 7.0, ton::bakir());
    ui.label(RichText::new(if corseus_ortak::dil::ingilizce() { format!("{d}%") } else { format!("%{d}") }).font(kalin(13.5)));
}

fn manzara(p: &egui::Painter, r: Rect) {
    let orta = r.center().x;
    for (sol, gok, gunes, dag, on) in [(true, 0x8C9699, 0xB4BBBB, 0x6F7A7C, 0x596365), (false, 0x58BDD0, 0xFFD25E, 0x2E9A7E, 0x17705B)] {
        let k = if sol { Rect::from_min_max(r.min, pos2(orta, r.bottom())) } else { Rect::from_min_max(pos2(orta, r.top()), r.max) };
        let p = p.with_clip_rect(k);
        p.rect_filled(r, 10.0, ton::renk(gok));
        p.circle_filled(r.min + r.size() * vec2(0.62, 0.3), r.height() * 0.13, ton::renk(gunes));
        let n = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        for (a, t, b, c) in [(-0.05, 0.28, 0.6, dag), (0.4, 0.74, 1.05, dag), (0.12, 0.5, 0.88, on)] {
            let ust = if c == on { 0.5 } else { 0.34 };
            p.add(egui::Shape::convex_polygon(vec![n(a, 1.0), n(t, ust), n(b, 1.0)], ton::renk(c), Stroke::NONE));
        }
    }
    p.vline(orta, r.y_range(), Stroke::new(4.0_f32, Color32::WHITE));
}

impl Uygulama for Program {
    fn her_kare(&mut self, k: &mut Kabuk) {
        self.d.tik(&k.ctx);
        if let Some(e) = self.d.hata.take() {
            k.soyle(ikif!("Kaydedilemedi: {e}", "Could not save: {e}"));
        }
        let mut y = k.birakilan();
        if let Some(s) = bitti(&mut self.secilen, &k.ctx) {
            y.extend(s);
        }
        if self.isler.is_none() || !y.is_empty() {
            self.topla(y, k);
        }
        if let Some(g) = bitti(&mut self.toplanan, &k.ctx) {
            let bos = g.is_empty();
            let var: std::collections::HashSet<PathBuf> = self.kareler.iter().map(|k| k.yol.clone()).collect();
            let yeni: Vec<Kare> = g.into_iter().filter(|k| !var.contains(&k.yol)).collect();
            if yeni.is_empty() {
                k.soyle(if bos { iki("Burada açabildiğim bir fotoğraf yok.", "No photo I can open here.") } else { iki("Bunlar zaten listede.", "These are already in the list.") });
            } else {
                self.kareler.extend(yeni);
                self.biten = None;
            }
        }
        if let Some(y) = bitti(&mut self.logo_secilen, &k.ctx).and_then(|v| v.into_iter().next()) {
            // Logo programın yanına kopyalanır: asıl dosya taşınsa da çalışır.
            match resim::oku(&y).and_then(|r| resim::sigdir(&r, 2000).save(&self.logo).map_err(|e| e.to_string())) {
                Ok(_) => {
                    self.logo_no += 1;
                    self.biten = None;
                }
                Err(_) => k.soyle(iki("Bu resim logo olarak açılamadı.", "This picture could not be opened as a logo.")),
            }
        }
        if let Some(y) = bitti(&mut self.yer_secilen, &k.ctx).and_then(|v| v.into_iter().next()) {
            self.d.yaz().klasor = Some(y);
        }
        if let Some(s) = bitti(&mut self.isler, &k.ctx) {
            if let Some(e) = &s.hata {
                k.soyle(ikif!("Başlayamadı: {e}", "Could not start: {e}"));
            } else {
                for kr in &mut self.kareler {
                    kr.hata = s.olmayan.contains(&kr.yol);
                }
                if s.durdu {
                    k.soyle(iki("Durduruldu. Biten fotoğraflar klasörde.", "Stopped. Finished photos are in the folder."));
                }
                self.biten = Some(s);
            }
        }
        if k.cevap(1) {
            let mut g = std::mem::take(&mut self.geri);
            g.retain(|x| !self.kareler.iter().any(|k| k.yol == x.yol));
            self.kareler.splice(0..0, g);
        }
        self.hazirla(k);
        if self.isler.is_none() && !k.soru_acik() && k.ctx.memory(|m| m.focused().is_none()) {
            let (sol, sag, sil) = k.ctx.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight), i.key_pressed(Key::Delete)));
            if sol && self.secili > 0 {
                self.secili -= 1;
                self.kaydir = true;
            }
            if sag && self.secili + 1 < self.kareler.len() {
                self.secili += 1;
                self.kaydir = true;
            }
            if sil {
                self.cikar(self.secili);
            }
        }
    }
    fn ciz(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        ui.visuals_mut().extreme_bg_color = ton::kart();
        if self.kareler.is_empty() {
            self.karsilama(ui, k);
            return;
        }
        let r = ui.max_rect();
        let alt = Rect::from_min_max(pos2(r.left(), r.bottom() - 66.0), r.max);
        let sec = Rect::from_min_max(pos2(r.left(), alt.top() - 156.0), pos2(r.right(), alt.top()));
        let ser = Rect::from_min_max(pos2(r.left(), sec.top() - 88.0), pos2(r.right(), sec.top()));
        self.karsilastir(ui, Rect::from_min_max(r.min, pos2(r.right(), ser.top())));
        self.serit(ui, k, ser);
        let acik = self.isler.is_none();
        ui.add_enabled_ui(acik, |ui| self.secenekler(ui, k, sec));
        self.alt(ui, k, alt);
    }
    fn ayarlar(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        kabuk::baslik(ui, iki("Yeni fotoğraflar nereye?", "Where do new photos go?"));
        let m = match &self.d.klasor {
            None => iki("Fotoğrafların yanına açılan yeni bir klasöre", "Into a new folder next to your photos").to_string(),
            Some(y) => y.display().to_string(),
        };
        ui.add(egui::Label::new(RichText::new(m).font(yazi(14.0)).color(ton::sonuk())).truncate());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.yer_secilen.is_none(), |ui| {
                if tema::dugme(ui, "", iki("Hep aynı klasöre", "Always one folder"), Tur::Yan, 34.0, 0.0).clicked() {
                    self.yer_secilen = Some(k.sec(iki("Klasör seç", "Choose a folder"), ("", ""), Neyi::Klasor));
                }
            });
            if self.d.klasor.is_some() && tema::dugme(ui, "", iki("Yanlarına", "Next to them"), Tur::Yan, 34.0, 0.0).clicked() {
                self.d.yaz().klasor = None;
            }
        });
    }
    fn birak(&mut self) {
        if let Some(i) = &self.isler {
            i.pay.dursun();
        }
        self.d.simdi();
    }
}
