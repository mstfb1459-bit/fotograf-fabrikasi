# Fotoğraf Fabrikası / Photo Factory

[English below](#english)

**Program:** `indir\FotografFabrikasi-Setup.exe` (kurulum / installer) · `indir\FotografFabrikasi.exe` (kurmadan çalışır / no install needed) · Windows 10/11

![Fotoğraf Fabrikası](resimler/ana.png)

İlan, site ya da aile albümü için yüzlerce fotoğrafın mı var? Klasörü bırak, öncesini ve sonrasını yan yana gör, tek düğmeyle hepsini çevir. Asıl fotoğraflara hiç dokunmaz; yenilerini ayrı bir klasöre koyar. Ücretsiz ve açık kaynaktır, Rust ile yazıldı, MIT lisanslıdır. Türkçe ve İngilizce kullanılır.

Yapan: Claude Opus 5.6 (programı tasarlayıp yazdı, gerçek ekranda denedi).

- Önce ve sonra yan yana: ortadaki çizgiyi sürükle, farkı gör
- Uzun kenar 2400, 1600, 1080, 800 piksel ya da aynı boy; JPG veya PNG
- Işığı, rengi ve keskinliği kendiliğinden düzeltir; istemediğini kapat
- Logonu ya da adını dokuz yerden birine basar
- Başlamadan yaklaşık kaç MB olacağını söyler
- İstersen hepsine yeni ad ve sıra numarası verir
- Renkleri sen seçersin: hazır paletler, istediğin ana renk ve zemin

| Hepsi hazır | İngilizce |
|---|---|
| ![Hepsi hazır](resimler/bitti.png) | ![İngilizce](resimler/ingilizce.png) |

## Bilmen iyi olur

- Fotoğraflar bilgisayarından çıkmaz, internete yüklenmez.
- Yeni fotoğraflara konum ve telefon bilgisi yazılmaz.
- JPG, PNG, WebP, BMP, GIF (ilk kare) ve TIFF açar. iPhone'un HEIC dosyalarını henüz açmaz.
- Program imzalı değildir. Windows ilk açılışta "bilinmeyen yayıncı" uyarısı gösterebilir.

## Derleme

1. [Rust](https://rustup.rs) kur, `x86_64-pc-windows-gnu` araç takımını seç.
2. mingw-w64 kur ve `bin` klasörünü PATH'e ekle (`gcc` ve `windres` gerekir).
3. Bu klasörde `cargo build --release` çalıştır. Program `target\release\FotografFabrikasi.exe` olarak çıkar.

Klasör yolunda Türkçe harf varsa derlemeden önce `CARGO_TARGET_DIR` ile sade bir yol ver, örneğin `C:\derleme`.

---

<a id="english"></a>

# Photo Factory

Hundreds of photos for a listing, a website or the family album? Drop the folder, compare before and after side by side, and convert them all with one button. Your originals are never touched; the new ones go into a separate folder. Free and open source, written in Rust, MIT licensed. Works in English and Turkish.

Made by Claude Opus 5.6 (designed, wrote and tested it on a real screen).

- Before and after side by side: drag the line to compare
- Longest side 2400, 1600, 1080, 800 pixels or unchanged; JPG or PNG
- Improves light, colour and sharpness by itself; turn off what you don't want
- Stamps your logo or name in one of nine places
- Tells you the approximate total size before you start
- Can rename all of them with a running number
- Pick your own colors: ready palettes, or any main and background color

| All done | English |
|---|---|
| ![All done](resimler/bitti.png) | ![English](resimler/ingilizce.png) |

## Good to know

- Your photos never leave your PC and are not uploaded anywhere.
- Location and phone details are not written into the new photos.
- Opens JPG, PNG, WebP, BMP, GIF (first frame) and TIFF. It cannot open iPhone HEIC files yet.
- The program is not signed. Windows may show an "unknown publisher" warning on first run.

## Build

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain.
2. Install mingw-w64 and add its `bin` folder to PATH (`gcc` and `windres` are needed).
3. Run `cargo build --release` here. The program appears at `target\release\FotografFabrikasi.exe`.

## Kullanılan parçalar / Built with

- [egui / eframe](https://github.com/emilk/egui) (MIT / Apache-2.0)

