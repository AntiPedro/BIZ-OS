# Golden Gate kaynak dökümü

Desktop 2.0 kullanımı. `surgir.inc` yerel rust-teste/comum/src/liquido.rs
77–85, 389–435 ve 1477–1531 satırlarını içerir. RectF uyumluluğu
linux-live/glass.rs içindedir. Popup hareketi Surgir::passo ile hesaplanır.
Masaüstü ve Dosyalar eylemleri shell/src/mesa.rs ve apps/finder/src/acoes.rs
menü akışlarına göre GTK, Gio ve Python ile uygulanır. Windows API içeren
bu iki modül Linux derlemesine bağlanmaz.

`thumb.inc`, yerel rust-teste/comum/src/liquido.rs dosyasından V2 (18–33,
impl kapanışı eklendi), Thumb, ThumbFlex ve ThumbFrame (770–836) tanımlarını
taşır. Dosyalar, Fotoğraflar ve Ayarlar yan çubuklarında BLOB yayını kullanır.
Shell/src/vidro.rs içindeki LuzSegue, Dock parlamasının konumunu kontrol eder.
Dock sürükleme eşikleri, boşluk hesabı ve kaldırma etiketi shell/src/dock.rs
layout, arrasta_paint ve fare mesajlarından GTK olaylarına uyarlanmıştır.

Linux Live için liquid_native.inc doğrudan yerel rust-teste paketinden alınır.
comum/src/liquido.rs satır 69–76, 305–322, 332–387, 886–895 ve 953–1017
ile shell/src/vidro.rs satır 13–54 ve 109–202 kullanılır. Material impl bloğu
REGULAR sonrasında kapatılır. shell/src/dock.rs mag_falloff_curve ve
shell/src/anim.rs satır 85–142 aynı dosyadadır. Linux derlemesi glass.rs
ile bu parçaları libglass.so içine bağlar. Windows hız ayarı yerine varsayılan
1.0 kullanılır. liquido_gpu.rs bevel, lensf ve shade işlemlerinin bir alt kümesi
CPU için yeniden yazılmıştır. Arka planda XComposite ve duvar kâğıdı kullanılır.
Firefox profilinde apps/safari/src/ui.rs içindeki BARRA, LATERAL_W ve
layout_base boyutları kullanılır. Web motoru Firefox ESR olarak kalır.

Kaynak, kullanıcının verdiği BızOS_2.0-main paketinin rust-teste ağacıdır.
Proje bağlantısı https://github.com/the-anonymous-vigilante/WacOS_2.0
Yerel paketin Licence.md metni bu dizinde korunmuştur. Çevrimiçi sürümle
eşitliği doğrulanmamıştır. Üçüncü taraf varlıklarına bu kısa metinden
hareketle izin atfedilmedi. Windows ikilileri ve ekran görüntüleri aktarılmadı.

| Dosya | Kaynak ve uyarlama |
| --- | --- |
| words.rs | apps/notas/src/editor.rs içinden is_word, prev_word ve next_word. Text ve Notlar için doğrudan derlenir. UTF-8 konumlarını Bız OS dönüştürür. |
| palette.rs | apps/terminal/src/main.rs ANSI ve palette256. Terminal colors komutunda kullanılır. |
| shell.inc | shell/src/anim.rs spring_cru ve shell/src/dock.rs mag_falloff. CI bu işlevleri örnekler. |
| fotos.inc | apps/fotos/src/main.rs layout içindeki sütun ve hücre hesapları. Boyutlar giriş olarak sağlanır. |
| golden_source.inc | Dock, menubar, comum vidro ve Safari ifadeleri. |
| golden_sq.inc | janelas/src/sq.rs köşe profilleri. |
| desktop_source.inc | mesa, mj1, sombra, Finder, Terminal ve Relogio yerleşimleri. |
| motion_source.inc | anim, genio, backdrop, launchpad, widgets, calculadora ve uygulama metrikleri. |
| overview.inc | shell/src/missioncontrol.rs overview_targets. |

*.inc kaynaklarını ci/golden.rs, ci/motion.rs ve ci/desktop.rs derler.
Çizim ve olaylar Bız OS içinde işlenir. Önceki aktarım geçmişi GOLDEN.md içindedir.

materials.inc contains the five additional Material profiles from the supplied
rust-teste/comum/src/liquido.rs lines 1018–1115 in a separate impl. The CPU
adapter uses the lensf, side and pinch formulas in liquido_gpu.rs with a
three-channel approximation for dispersion. REGULAR, THICK and CLEAR are
used in the shell. LENS and BLOB variants are exposed for interactive controls.

shell_geometry.inc carries the supplied shell/src/dock.rs mag_integral and
mag_falloff functions, apps/finder/src/main.rs accent palette, finder/src/base.rs
list metrics and ajustes/src/main.rs spacing. The Linux adapter applies the
integrated displacement around the center of a fixed set of launchers. The
layout exporter reads the numeric constants without executing scripts.

dock_material.inc contains the Dock's Material::REGULAR overrides directly
from shell/src/dock.rs. GTK press, release and grab loss map to the source
WM_LBUTTONDOWN, WM_LBUTTONUP and WM_CAPTURECHANGED handlers. The same item
must receive both edges. No simulated travelling light is added to the rim.

mesa_menu.inc reuses the sizing functions of comum/src/ctxmenu.rs (867–954)
and the cell measurement body of shell/src/mesa.rs (302–306). The Linux
desktop reads GRID exported by the original cell_rect. XDG and Gio back
the desktop items. GTK menus, selection events and app routing replace
the Windows-specific window procedure and shell commands.

app_geometry.inc includes the supplied apps/notas/src/main.rs list row
calculation and constants from notas, calendario, lembretes and textedit.
The GTK calendar, notes list, reminders cards and plain text editor consume
these metrics through libglass. The editor's font and alignment are view
preferences only. Documents stay UTF-8 plain text.

## Linux Live Desktop 3.0

`live.inc` dosyasına yerel shell/src/genio.rs 34–35, mesa.rs 1749–1778,
central.rs 54–62, notificacoes.rs 49–70, spotlight.rs 54–61 ve
apps/ajustes/src/main.rs 83–113 içindeki ölçüler ve sınıflandırma alındı.
dock.rs 2004 kenar denetimi, X11 değerlerini parametre olarak alır.
motion_source.inc içindeki strip işlevi gerçek pencere koordinatlarıyla
çağrılır. GTK ve Cairo panelleri Linux için yazıldı. Kaynak ekranları,
kişisel bildirimler ve Windows uygulama verileri aktarılmadı.

## Linux Live uygulama modelleri

Kullanıcının sağladığı rust-teste paketindeki şu kaynaklar Linux Live için libglass.so içine derlenir.

* apps/ajustes/src/busca.rs içindeki arama, puanlama, tek yazım hatası düzeltme ve testler busca.rs dosyasındadır. DirectWrite çizimi çıkarıldı. NormalizeString yerine Türkçe ve Latin harflerini eşleyen Rust kodu kullanılır.
* apps/ajustes/src/paginas.rs içindeki geral grupları ve Türkçe metinler GTK ayarlarına uyarlandı. Konuk oturumunun desteklemediği platform servisleri taşınmadı.
* apps/relogio/src/timer.rs ve apps/lembretes/src/repeat.rs doğrudan alınmıştır. Saat zamanlayıcısı ve Takvim ay geçişi bu modelleri kullanır. Ses dosyaları aktarılmadı.
* comum/src/unidades.rs doğrudan kullanılır. idioma_tr.rs dosyası comum/idioma ve base altındaki Türkçe sözlüklerden seçilen birim adları ve yerel dil uyarlamasıdır. Hesap Makinesi ve Spotlight aynı dönüşüm kodunu çağırır.
* math_notes.inc, apps/notas/src/dados.rs dosyasının matematiksel not ayrıştırıcısını içerir. Girdi GTK metninden alınır ve özgün belgeye sonuç eklenmez.

Linux uyarlamaları linux-live/content.rs ve content.py içinde bulunur. Kaynak paketinin lisans metni bu dizindedir.

sidebar.rs, apps/ajustes/src/paginas.rs renklerini ve paginas3.rs içindeki
sidebar_items kayıtlarının kimlik, grup ve renklerini içerir. Linux tarafı
desteklenen sayfaları kimlikle eşleyip GTK simgelerini ve konuk verilerini kullanır.

linux-live/widgets.py, shell/src/widgets.rs içindeki SMALL, MEDIUM, GAP,
MARGIN, RADIUS_SEQ, face kadranını, varsayılan şehirleri ve altı saatlik
tahmin düzenini Cairo ve Python zoneinfo ile uygular. Tahmin isteği
yalnızca karta tıklanınca yapılır.
