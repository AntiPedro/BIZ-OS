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

## Bız OS v0.18.0

See third_party/GoldenGate/README.md for source paths. The five .inc files
formerly in ci/ moved there. The 2560 x 1080 reference shows a Photos
window of about 1250 x 782 with a 161 px sidebar. Finder is about 1004 x
668. Bız OS limits windows to available space. The previous Files toolbar
crossed the sidebar. Its controls now start after the sidebar. The menu
keeps its 30 px hit area. See assets/Baker-Beach.md for the new wallpaper.

- F5 opens the grid. Hatırlatıcılar supports ten session items. Enter adds
  or toggles. Delete removes. There is no alarm service.
- Arşiv handles one root file at a time using bounded BZR1 run-length
  encoding. Enter creates a file. ZIP and recursive extraction are absent.
- Ekran Alıntısı saves a 48 x 27 P6 preview with Enter within the 4096 byte
  VFS limit. QEMU captures full resolution in CI.
- Tab switches Files folders, filters and history between two slots.
  Column view previews the selected folder. Ctrl+F searches.
- Photos uses VFS folders as albums. Click an image to preview, click
  again for 2x and 4x, Esc to return. F11 toggles fullscreen.
  P6 is read directly. JPG and static PNG are decoded on selection
  up to 96 x 96 with one cached raster per window. Other compressed
  files show names until opened. Video playback remains shared.
- Web supports local HTML and limited styling. Ctrl+N creates up to six
  tabs. Ctrl+S remembers one favorite in memory and Ctrl+O visits it.
- Type in Settings to filter controls. Esc clears the query. Physical
  resolution selection remains a boot option.
- Ctrl+Left/Right navigates words in Notes and Text. The atlas covers 131
  characters including Turkish. Kerning covers selected pairs. Full
  Unicode shaping is absent.
- PROFILE samples up to 128 render batches using the ACPI PM clock when
  available. min_us, avg_us, p99_us and max_us describe CPU paint costs.
  fps counts updates over the preceding interval including idle time.
  RENDER and FADE END remain separate. No sustained 60 Hz guarantee.
- ci/gallery.py checks dimensions, contrast and visible changes.
  ci/compare.ps1 builds a local review page from the reference and
  downloaded guest captures. Visual parity still needs manual review.

The CPU compositor, boot-time parallel work and VirtIO scanout mirror
remain in use. There is no general GPU renderer. User space, scheduler,
storage format and guest network permissions are unchanged.
