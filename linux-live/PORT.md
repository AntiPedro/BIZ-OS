# Bız OS Linux Live • Golden Gate

## Sentez AI

Super + Q, Dinamik Ada veya Spotlight ile açılır. Yerel sekme “Neden
kasıyor?”, “Sesi 40 yap”, “Oyun modu”, “Ayarları kaydet” ve “Geri al”
gibi Türkçe komutları çevrimdışı işler. Eylemler ön izleme ve onay ister.
Son on kayıt Dock büyütmesi, simge ve pencere animasyonları, otomatik
gizleme, hareket azaltma ve işlemci ile bellek göstergelerini kapsar.
Geri yükleme açık uygulamalara veya belgelere dokunmaz.

Hizmet bağlantısında OpenAI uyumlu API taban adresini (örneğin
`https://sunucu.example/v1`), modelini ve gerekiyorsa anahtarını gir.
Sohbet son beş turu içerir. Model yanıtları komut olarak yorumlanmaz.
Konuş düğmesi en fazla sekiz saniyelik sesi bellekte tutar. Sesi gönder
ile `audio/transcriptions` kullanılır. Metni göndermeden önce düzenleyebilirsin.
Seslendirme yerel eSpeak NG ile yanıtın ilk 320 karakterini okur.

## Kişisel disk

Varsayılan açılış geçicidir. Kişisel disk için aynı Actions çalışmasının
`biz-personal-disk` paketinden `biz-home-template.qcow2` dosyasını `build/vm`
içine koy. İlk çalıştırmada `-Persistent -HomeTemplateSha256 <HOME-SHA256SUMS içindeki değer>`
seçeneklerini kullan. Sonraki açılışlar için `-Persistent` yeterlidir.
Başlatıcı 8 GiB kapasiteli, kullanıldıkça büyüyen `build/vm/biz-home.qcow2`
kopyasını bütün sürümlerde yeniden kullanır. Kopyayı yedeklemek için önce
sanal makineyi kapat. Disk şifresizdir. Ev klasörü korunur, sistem paketleri
ve canlı kullanıcı parolası korunmaz. Sistem Ayarları → Sistem bölümünden
bağlanma durumunu doğrula.

## Canlı oturumda ses

Windows başlatıcısı varsayılan olarak yalnız hoparlörü açar. `-Audio Duplex`
Windows'un varsayılan çıkışını ve mikrofonunu DirectSound üzerinden sanal
Intel HDA kartına bağlar. `-Audio Off` ses kartını kaldırır. Konuk uygulamaları
Duplex modunda mikrofon isteyebilir. Windows izinleri elle yönetilir.

Sistem Ayarları → Ses'te çıkış ve giriş için ayrı aygıt seçimi, düzey,
sessize alma ve yenileme bulunur. Hoparlör testi sırayla sol ve sağ kanalı
çalar. Giriş testi yalnız tıklanınca bir saniyelik tepe düzeyini ölçer,
ses dosyası oluşturmaz. Gelişmiş profiller ve uygulama yönlendirmeleri
için ses karıştırıcısını açın. Actions konuk aygıtlarını sessiz bir QEMU
arka ucuyla denetler. Fiziksel ses yolu Windows üzerinde ayrıca sınanır.

Üst çubuğun ortasındaki Dinamik Ada, yerel mpv oturumunun oynatma ve
on saniye atlama denetimlerini açar. Super+X Denetim Merkezi'ni açar.
Ayarlar → Denetim Merkezi üzerinden gösterge ve saat tercihleri değişir.
Ekran Süresi varsayılan olarak kapalıdır. Açıldığında sadece bu oturumun
ön plan uygulama sürelerini tutar. Windows hesapları ve aygıtları okunmaz.

Dock, Openbox tarafından yönetilen normal uygulama pencerelerini izler.
XComposite ile tutulan son kare, küçültme ve geri yükleme arasında aynı
Rust eğrisinde çizilir. Görev listesinden gizlenen pencereler, iletişim
kutuları ve 3,2 milyon pikselden büyük yüzeyler bu geçişi kullanmaz.

1600 × 900 ve üzeri masaüstlerinde dünya saatleri, hava durumu,
analog saat ve takvim sağda başlar. Hava durumu kartına tıklayınca
İstanbul için Open-Meteo tahmini, gün doğumu ve gün batımı alınır.
Konum algılanmaz. Masaüstüne sağ tıklayarak kartlar ayrı ayrı kapatılabilir.

## Desktop 3.0

Saat düğmesi veya Super+B ile konuk bildirimleri ve takvim açılır.
Super+X Denetim Merkezi’ni, Super+S yerel aramayı açar. Spotlight en
fazla 10.000 giriş tarar ve sorguları internete göndermez. Denetim
Merkezi’nde parlaklık XRandR ile yalnızca konuk görüntüsüne uygulanır.
Sistem Ayarları → Masaüstü ve Dock → Dock’u gizle seçenekleri arasında
pencereyle çakışınca gizleme bulunur. İmleci alt kenara götürmek Dock’u
geri getirir. Masaüstü menüsündeki Temizle yalnızca simge konumlarını
sıfırlar. Yığınlar dosyaları taşımadan türlerine göre gruplar.

## Desktop 2.0

Masaüstü menüsündeki Araç Takımları, sıralama ve görünüm seçenekleri
canlı oturumun ev dizininde saklanır. Dosyalar ve masaüstü kendi dosya
panosunu paylaşır. Dosyalar’dan sürüklemek kopyalar. Masaüstü içinden
klasöre bırakmak taşır. ZIP çıkarma yeni bir klasöre yapılır.
Ctrl+T ve Ctrl+W dosya sekmelerini yönetir. Terminalde Ctrl+Shift+T ve
Ctrl+Shift+W kullanılır. Fotoğraf düzenlemeleri ayrı PNG dosyasına yazılır.

Ses, mağaza, bildirim ve kilit işlemleri konuktaki PulseAudio, GNOME
Software, Dunst ve i3lock hizmetlerini kullanır. Kilit için konuk parolası
gereklidir. Mağazanın çevrimiçi bölümleri ağsız oturumda çalışmaz.
golden-gate-desktop-3 çıktısı aynı sürümün bağımlılıklarını ve görsellerini
içeren bir konuk için uygulama dosyalarıdır. Tek başına başlatılamaz.

Bu dal bağımsız çekirdekle aynı depoda kalır. Linux oturumunu Openbox, Picom ve GTK 3 yürütür.
Windows kabuğu ve uygulama ikilileri ISO’ya girmez. Deneme oturumu kapanınca ev dizini sıfırlanır.

## Aktarım sınırları

| Kaynak | Linux karşılığı |
| --- | --- |
| shell/dock ve anim | ci/golden.rs ile üretilen METRICS, STEP, HOP ve ZOOM tabloları. GTK ve Cairo çizimi, Wnck pencere seçimi |
| shell/menubar | BAR yüksekliği. Dosya ve pencere menüleri, X11 kısayolları. Uygulamaların kendi tüm menülerini dışa aktarmıyor |
| janelas | LIGHTS paletinden Openbox başlık düğmeleri ve maskeler. GTK istemci dekorasyonları ayrı stil kullanır. GTK4 ve özel başlık çubukları aynı olmayabilir |
| fotos | PHOTO_GRID sütunları ve PHOTO_HEADER yüksekliği. Yerel dizin görünümü, küçük resimler ve Ristretto önizlemesi |
| terminal, calculadora | TERM ve KEYS tabloları. VTE ile Bash, dört işlem, Rust ile derece ve radyan destekli bilimsel işlemler ve birim dönüşümleri |
| finder, ajustes | GTK gezinme, arama, klasörler ve ayarlar. Dosya yönetiminin kalan işlemleri PCManFM ile yapılır |
| notas, lembretes, textedit | Oturumluk notlar, tek seferlik ve yinelenen hatırlatıcılar, UTF-8, UTF-8 BOM ve UTF-16 LE metin |
| relogio, calendario | Tur süreli kronometre, geri sayım, aylık takvim ve etkinlik kaydı. Alarm için GNOME Saatler |
| musica, quicktime | Müzik klasöründe arama, paylaşılan mpv oynatıcı, geçen süre ve 10 saniye atlama |
| safari, mapas | Okuma Listesi ve kayıtlı yerler. Firefox ESR ve Apple Maps web araması. GNOME Haritalar ayrıca açılabilir |
| preview, monitor, arquivador | Döndürme, ölçek ve PNG kopyası, PDF için Evince, /proc tabanlı Görevler, ZIP, diğer biçimler için File Roller |
| contatos, clima | Kişi ekleme, arama, silme ve vCard. Şehir ve koordinatla Open-Meteo tahmini. İstek için internet gerekir |
| photobooth, captura | Konuk kamera listesi ve Cheese, zamanlı tam ekran, pencere ve alan çekimi için scrot |
| appstore, timemachine | Yüklü uygulama araması ve GNOME Software. Yedekler klasöründe geçici ZIP kopyaları ve Déjà Dup bağlantısı. Kalıcı yedekleme ve paket kurulumu sınanmadı |
| forcar, kit-galeria | Normal pencereleri listeleme, kapatma ve onayla X11 istemcisini sonlandırma. Etkileşimli GTK bileşenleri |
| setup, troca, cantos, titulos | Hoş Geldiniz oturum ayarlarını açar. Başlık ve pencere köşelerini GTK ve Openbox yönetir. Windows kabuğu değiştirme ve disk kurulumu yok |

Kaynak işlevler ve lisans notları third_party/GoldenGate ve assets/tahoe altında korunur.
Kaynak masaüstünün fotoğrafı, Windows servisleri, DWM önizlemeleri, WebView2,
yükleyici ve Windows kancaları taşınmadı.
Linux cam efekti, arka plandaki duvar kâğıdının bir şeridini bulanıklaştırıp
libglass.so ile kenarlarda renk kanallarını farklı mesafelerde örnekler.
X11 Composite kullanılabiliyorsa alttaki pencereler de örneklenir. Pencere
hareketinde cam dokusu gecikmeli yenilenir. Super + F8 son Dock
animasyonunun GTK kare aralıklarını gösterir. Monitör FPS ölçümü değildir.
Ctrl + M veya sarı düğme, Bız uygulamalarında genio.rs kaynaklı STRIPS
ve FADE tablolarıyla pencereyi küçültür. Geri yükleme aynı eğriyi ters yönde izler.
Super + Tab, Mission Control düzen tablosuyla oturum pencerelerini gruplar.
Görünür pencereler sırayla yenilenir. Bız uygulamalarının kendi küçültme
komutu son kareyi pencere özelliğinde tutar. Kare yoksa simge gösterilir.
Baker Beach ve strait mevcut Bız OS görselleridir. Klasördeki her varlığın yeniden dağıtım izni varsayılmadı.

## Masaüstü ve menüler

Masaüstü canlı oturumdaki XDG klasörünü izler. Ev, Uygulamalar ve Çöp Sepeti
kısayolları dosyaların yanındadır. Ctrl ile tıklama veya sürükleme birden
fazla öğe seçer. Sağ tık menüsü seçim ve klasöre göre değişir. Dosyalar
ve Fotoğraflar liste ve simge görünümünde aynı menüleri kullanır. F2 ad
değiştirir, Delete çöp sepetine taşır. Değişiklikler oturumla sınırlıdır.

Notlar ve Hatırlatıcılar arama ve listeden seçim sunar. Takvim bir gün
üzerinde sağ tıkla etkinlik girişi açar. Metin Düzenleyici düz metin kaydeder.
Yazı tipi ve hizalama yalnızca ekrandaki görünümü değiştirir.

Hatırlatıcılar → Tarih ve Saat ile bir zaman belirleyin. Menü çubuğu açıkken
on saniyede bir zamanı gelen kayıtları denetler. Pencere kapalıyken de bildirim
gösterir. Yinelenen kaydı tamamlayınca tarihi ilerler. Ayın 31’i seçildiyse
kısa aylarda son gün, martta tekrar 31’i kullanılır.

Görevler CPU sütununda tek sanal çekirdek yüzde 100 sayılır. İlk örnekten
sonra süreçlerin CPU süresi farkı ölçülür. PID ve başlama zamanı birlikte izlenir.

## Kontrol

Dock’ta simgeyi yatay taşıyarak sırala, yukarı sürükleyip Kaldır göründüğünde
bırak. Bu işlem uygulamayı silmez. Açık bir uygulama simgesi kapanana kadar
Dock’ta kalabilir. Dosyalar ve Çöp Kutusu sabittir.
Super + Boşluk ile Uygulamalar’ı açıp bir simgeyi Dock’a sürükle veya sağ
tıkla. Simge sırası canlı oturumun ev dizinine kaydedilir. Ayarlar içindeki
Masaüstü ve Dock bölümünden düzeni sıfırlayabilirsin.

Normal QEMU oturumunda ağ kartı yoktur. Ağ paneli konukta görünen adresleri
gösterir. Ayrı Actions testi geçici bir VirtIO ağ kartıyla ikinci kez önyükleme
yapar. `biznet` ve Ağ içindeki İnterneti Denetle komutu example.com için
TLS doğrulaması ve içerik denetimi yapar. Firefox kendi profilini kullanır.

Actions, geçici Xvfb ortamında dosya gezinmesini, galeriyi, metin kaydını,
not ve listeyi, bölme ve sıfıra bölmeyi denetler. QEMU ekran kontrolü uygulamaların
açılış ve kapanışındaki görüntü farkını ölçer. Bu kontrol piksel eşitliği veya her
menünün doğrulandığı anlamına gelmez. Ekranlar linux-desktop-check çıktısında bulunur.
Super + Boşluk uygulamaları, Super + Tab pencere listesini açar.
Super ile E, P, N, A, T, C, D, K sırasıyla dosyalar, fotoğraflar, notlar,
ayarlar, terminal, hesap makinesi, metin düzenleyici ve saati açar.
