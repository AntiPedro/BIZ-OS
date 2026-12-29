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
