; Fotoğraf Fabrikası kurulum programı: ISCC /DKaynak=<release klasörü> kurulum.iss
#define Ad "Fotoğraf Fabrikası"
#define Kimlik "8698F690-42D1-52AC-95F9-2B365C6B6F61"
#define Exe "FotografFabrikasi.exe"
#ifndef Kaynak
  #define Kaynak SourcePath + "..\target\release"
#endif
#define Surum GetStringFileInfo(Kaynak + "\" + Exe, "ProductVersion")
#define Site "https://github.com/mstfb1459-bit/fotograf-fabrikasi"
#ifndef Cikti
  #define Cikti SourcePath + "..\indir"
#endif
#define CiktiAdi "FotografFabrikasi-Setup"
#define Simge SourcePath + "logo.ico"
#define Resim SourcePath + "logo.png"
#define YanResim SourcePath + "yan.png"
#define Kilit "Local\Corseus.FotografFabrikasi"
#define Veri "{localappdata}\Corseus\FotografFabrikasi"

#include "sablon.iss"

[Files]
Source: "{#Kaynak}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
