# Bız OS geliştirme notları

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

## Sonraki adımlar

1. Onaylı push sonrasında aynı commit'in Actions loglarını takip et. Hataları yerelde düzelt, tekrar göndermeden onay al.
2. .github/workflows/boot.yml içinde 1024×768 yayın adayı, 800×600 geçici ISO ve ayrı hata testi ISO'su var. ci/terminal_test.py seri çıktı, QEMU monitör girişi ve PPM piksellerini kontrol ediyor. Yalnız başarılı yayın ISO'su artifact olarak yükleniyor.
3. v0.5 için masaüstü referans projesini kullanıcı sağlayacak. Görünüm kararı vermeden önce referansı incele. Şimdilik görev çubuğu, başlat menüsü ve masaüstü ekleme.
