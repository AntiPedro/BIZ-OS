# Golden Gate kaynak aktarımı

Kaynak, kullanıcı tarafından sağlanan BızOS_2.0-main klasörüdür. Orijinal
kaynaklar yerel build/GoldenGate-source altında tutulur. Windows kabuğu,
üçüncü taraf uygulamaların tamamı ve kurulum dosyaları yayımlanmaz.

| Kaynak | Kullanım |
| --- | --- |
| rust-teste/shell/src/dock.rs | pad_top, pad_bottom, pad_x, margin, sep_w, slot, dock_radius, mag_integral, hop_ms ve bounce_hop |
| rust-teste/shell/src/menubar.rs | bar_pt, pad ve tema_seq |
| rust-teste/comum/src/vidro.rs | contorno_de ve borda içindeki ışık yoğunluğu, yayılım ve çevre çizgisi ifadeleri |
| rust-teste/apps/safari/src/ui.rs | BARRA ve adres alanının merkez ve genişlik hesabı |
| icones/tahoe/Safari.png | Bız Web simgesi. Tema atfı assets/tahoe/NOTICE.md içindedir |

ci/golden_source.inc alınan fonksiyonları ve ifadeleri içerir. ci/golden.rs
Golden Gate ayarlarını sağlayan bağdaştırıcıdır. GitHub Actions bu programı
Ubuntu üzerinde çalıştırıp tam sayı tablolarını üretir. Çekirdek açılışta
Windows veya kayan nokta çalışma zamanı gerektirmez. Varsayılan simge 48,
yuva 51 ve menü 30 mantıksal pikseldir. Ekran kenarlarında büyüme sınırlandırılır.

Direct2D ve Win32 çizim çağrılarının yerini Bız OS framebuffer çizimi alır.
Adres çubuğunun sol ve sağ sınırları mevcut geri, ileri ve git kontrollerine
göre verilir. Edge WebView2 dahil edilmez. Uygulamalar, pencere yönetimi,
fontlar, sistem simgesi ve masaüstü işlevleri Bız OS içinde kalır.
Kaynak paketteki diğer bağımsız varlıklar için ayrı izinler gerekebilir.

## Bız OS v0.16.0

The supplied rust-teste/janelas/src/sq.rs is included as ci/golden_sq.inc.
The host generator samples both continuous corner profiles at 16 subpixel
positions. ci/desktop_source.inc contains mesa.rs cell placement, mj1.rs
integrated light colors, sombra.rs erf, Finder list dimensions, Terminal
padding and colors, and Relogio dial and hand calculations. ci/desktop.rs
adapts these to integer lookup tables. Only the generated data enters the
guest. The clock uses the existing UTC+3 convention. Windows services,
native controls and web views are not part of this port.

The fourth plane is lent to the fade cache after client and lens drawing.
An ordinary repaint invalidates or replaces it. HD overlays bypass caching.
RENDER reused counts frames restored from this plane, including the last
transition frame. Compare render reports at equal viewport and workload.

## Bız OS v0.17.0

The host adapter in ci/motion.rs includes ci/motion_source.inc. The latter
uses the supplied rust-teste shell functions anim::bezier, genio::smooth,
genie_fade and genie_scurve. strip_at uses explicit rectangles in place of
the Windows singleton. CI samples 32 bands at 33 instants. The lateral
curve uses a representative 640 by 420 source. Vertical interpolation
uses each actual window and slot. This approximates the source at other
aspect ratios.

Other source inputs include launchpad::cell_center, widget sizing,
backdrop::menu_alpha, the liquid tile fill expression and key centres
from calculadora. Monitor, Fotos, Ajustes and TextEdit supply layout
constants. The Bız OS renderer, font engine, handlers and VFS remain native.
The four additional PNGs are credited in assets/tahoe/NOTICE.md.

F5 opens the searchable grid. F6 selects windows, F7 exchanges two window
stacks and F8 shows clock, memory and compositor statistics. These actions
also appear under Applications. Space previews a selected file. Esc leaves
the overlay. Drag the title to an edge to tile a sufficiently wide window.
The stacks share the active profile's app state. Grid tools use managed windows and appear in the Dock while open.
The supplied shell missioncontrol.rs overview_targets function is included
in ci/overview.inc. CI lays out 1–32 equal reference envelopes. Each actual
window is rendered from its current state into strips in the existing client
plane, then fitted to its envelope. Hidden windows also have a preview.
Bız Web keeps two independent local document tabs. Ctrl+N switches tabs
and Tab follows links. No external network access was added.
Notes use Ctrl+S to export a new RAM file. Music lists root PCM WAV clips
within existing VFS and AC97 limits. Date assumes a 2000-2099 RTC.
The counter measures repaint batches and average render time over a sample
of at least one second. Idle desktops do not repaint continuously.
