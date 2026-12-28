# Bız OS geliştirme notları

## Golden Gate yerleşim çalışması

- Son doğrulanan temel a21575b. Yeni kodun test durumunu GitHub Actions üzerinde commit kimliğiyle kontrol et.
- Arayüz Inter, terminal DejaVu Sans Mono kullanır. CI sabitlenmiş Google Fonts sürümünü indirir ve lisansları ISO içine koyar. ci/icons.py dört özgün simgeyi üretir. Çekirdek bunları çift doğrusal filtreyle ölçekler.
- Dock 1024×768 kipinde 65 piksel yüksekliğinde, simge boyu 41 piksel ve adım 54 pikseldir. Dar kipte ölçek küçülür. Kenar kırılması ve bulanıklık yalnız duvar kâğıdı örneklerinden hesaplanır. Menü ve simge yerleşiminde WacOS görselleri yalnız referanstır.
- Bu sürümde de yerel derleme ve otomatik test yok. Her push öncesi kullanıcı onayı gerekir.

## v0.5 görünüm güncellemesi

- Çalışan temel sürüm 2e6439b, yerel v0.5 etiketi. Önceki testler [Actions 52360433294](https://github.com/AntiPedro/BIZ-OS/actions/runs/52360433294) üzerinde geçti. Bu yeni arayüz değişikliklerinin durumunu son commit üzerinden ayrıca kontrol et.
- Golden Gate tema ekranları ve tanıtım videosu yerleşim referansıdır. WacOS dosyaları projeye dahil edilmedi. Duvar kâğıdı, simgeler ve bileşenler Bız OS için üretildi.
- CI, Ubuntu paketlerindeki DejaVu Sans ve Mono gliflerini ci/type_atlas.py ile build/type.bin dosyasına dönüştürür. Python ve Pillow yalnızca derleme sunucusunda kullanılır. ISO içinde DejaVu-LICENSE.txt bulunur. Eski 5x7 glif tablosu kaldırıldı.
- Yazı atlası 108 karakter ve beş stil içerir. Tam Unicode veya değişken DPI desteği yoktur. Saydamlık yazılımsaldır, bulanıklık duvar kâğıdı önbelleği üzerinde hesaplanır. Optik kırılma yoktur.
- İnceleme için her çözünürlükte desktop, dock-hover, window, settings ve terminal-window PNG çıktılarını kullan. Güncelleme için kullanıcı onayı gelmeden push yapma.

## v0.5 masaüstü adayı

- Son doğrulanmış sürüm [v0.4, 57892bc](https://github.com/AntiPedro/BIZ-OS/commit/57892bc). [GitHub Actions](https://github.com/AntiPedro/BIZ-OS/actions/runs/52355265089) ve yerel QEMU açılışı başarılı. v0.4 etiketi yerelde oluşturuldu.
- v0.5 hazırlanırken yerel derleme veya test yapılmadı. Yeni sohbette git status, git log, uzak etiketler ve aynı commit'in Actions sonuçlarını denetle. Onay gelmeden push yapma. Onaylı ilk push sonrasında CI hatası olursa düzelt ve yeni push için yeniden onay al.
- Bağımsız Rust çekirdeği grafik masaüstüne açılır. Dock veya sol üst menüden uygulama başlatılır. F1 terminali öne getirir. Sol üst pencere düğmeleri kapatır, küçültür ve büyütür. Grafik testinden exit ve Enter ile dönülür.
- src/desktop içinde olay döngüsü, pencere sırası, Dock, temalar, açılır menüler ve uygulamalar var. src/ui bileşenleri mevcut bitmap font ve çizim yordamlarını kullanıyor. Referans olarak yalnız WacOS genel yerleşimi incelendi. Lisans nedeniyle kod, simge, font ve görsel alma.
- Tamponun ikinci yarısı masaüstünde duvar kâğıdı önbelleği. Üst çubuk ve Dock altında tema değişiminde dokuz örnekli yumuşatma yapılıyor. Donanım hızlandırma veya cam kırılması yok. Tampon yetmezse metin kipine dönülüyor.
- Uygulamalar aynı çekirdek adres alanında, uygulama başına tek pencere. Terminalin 2048 karakterlik kayıt alanı oturum boyunca korunur. Gün batımı ve Gece temaları kalıcı değil. US klavye, Türkçe arayüz. Dosya yöneticisi, ağ ve ses yok.
- CI iki çözünürlükte masaüstü ve terminal penceresi PNG dosyalarını biz-desktop-screenshots paketine, ISO dosyasını biz-os-uefi paketine yükler. İndirme sırasında artifact adına göre seç ve SHA-256 doğrula. Ayrı hata testi ISO'su yayımlanmaz.

## Önceki sürümlerin notları
## v0.4 adayının başlangıç noktası

- Depo [AntiPedro/BIZ-OS](https://github.com/AntiPedro/BIZ-OS), dal `main`.
- Son doğrulanan sürüm [v0.3, 440784c](https://github.com/AntiPedro/BIZ-OS/commit/440784c). [Actions çalışması](https://github.com/AntiPedro/BIZ-OS/actions/runs/52351557017) geçti ve yerel QEMU seri portunda terminal doğrulandı. Bu commit için yerel `v0.3` etiketi oluşturuldu.
- v0.4 hazırlanırken derleme ve test yapılmadı. Yeni sohbette önce `git status -sb`, `git log -3 --oneline --decorate`, `git ls-remote origin refs/heads/main refs/tags/v0.3` ve `gh run list --limit 3` ile güncel durumu öğren. Bu notu güncel test sonucu olarak kullanma.

## Çalışma kuralları

- Rust no_std, no_main, x86_64-unknown-none ve gerekli Assembly. Limine v9, UEFI, QEMU Q35. Başka işletim sistemi çekirdeği yok.
- Derleme ve otomatik testler yalnızca GitHub Actions Ubuntu ortamında. Windows'a araç veya Rust hedefi kurma. Proje dışında dosya yazma. Gerçek disk, USB aktarımı, ağ kartı ve fiziksel bootloader kurulumu yok.
- Her push öncesi değişiklikleri, mevcut test durumunu ve commit mesajını gösterip açık onay al. Önceki onay yeni bir push kapsamıyor. Kimlik bilgilerini ve build klasörünü gönderme. GitHub noreply adresini kullan.
- Yerel QEMU ancak kullanıcı isterse ve CI geçerse. Projede build/vm/app altında taşınabilir QEMU, build/vm/template.fd altında değişken şablonu bulunabilir. ISO paketinin SHA-256 değerini GitHub artifact özetiyle karşılaştır. Her açılışta ayrı geçici OVMF değişken kopyası kullan. Firmware kodu ve ISO salt okunur, TCG, 256 MiB, VGA, PS/2, -nodefaults -nic none -machine q35,accel=tcg,usb=off. Terminal hazır bilgisini COM1 üzerinden doğrula. Önceki sürümlerin ISO dosyalarını koru.

## Kod haritası

- src/main.rs başlangıç ve terminal döngüsü. src/memory.rs, paging.rs ve heap.rs v0.3 çerçeve ayırıcısını, dört seviyeli heap eşlemesini ve 64 KiB heap'i içeriyor. Kesme, zamanlayıcı ve panic altyapısı korunuyor.
- src/graphics/framebuffer.rs Limine 32 bit RGB kipini, kanal kaymalarını ve satır adımını doğruluyor. canvas.rs iki görüntü için 4 KiB çerçeveler tutuyor. Biri terminalin kopyası, diğeri grafik çizim tamponu. 3072 çerçeve sınırı toplam 12 MiB. Daha büyük kiplerde veya bellek yetmezse grafik komutu terminalde hata bildiriyor. VSync yok.
- primitives.rs sınırlandırılmış şekiller ve metin, cursor.rs imleç katmanı, mod.rs geçici test sahnesi. Katmanlar dizi sırasıyla çiziliyor, tıklama sondan başa aranıyor. Odak testi var. Pencere yöneticisi veya masaüstü yok.
- src/ps2.rs iki portu başlatıyor. input.rs klavye ve işaretçi olaylarını yönlendiriyor. mouse.rs standart 3 bayt ve ID 3/4 için 4 bayt paketleri çözüyor. Klavye US, Türkçe glifler görüntülenebiliyor. İmleç yalnız grafik modunda.
- Terminalde `display` ve `mouse` bilgileri gösterir. `graphics` ile test ekranına geçilir. `exit` yazıp Enter ile terminal kopyası geri yüklenir ve grafik çerçeveleri iade edilir.
