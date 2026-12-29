# Bız OS uygulama araçları

Bu pakette x86_64 için iki NASM örneği, ABI 1 makroları ve paketleyici bulunur.
Derleme örneği GitHub Actions içinde proje kökünden çalışır.

~~~sh
nasm -f bin apps/factor.asm -o build/factor.bin
python3 ci/pack_biz.py build/factor.bin build/factor.biz
~~~

Giriş ofseti varsayılan olarak sıfırdır. sum.asm için paketleyiciye --entry 2
verilir. Kod konumdan bağımsız olmalı ve en fazla 4076 bayt tutmalıdır.
Paketleyici 20 bayt başlık ekler. CRC32 kazara bozulmayı denetler.

| Makro | EAX | Sonuç |
| --- | --- | --- |
| biz_pid | 1 | RAX içinde süreç kimliği |
| biz_ticks | 2 | RAX içinde açılıştan bu yana 100 Hz sayaç |
| biz_yield | 3 | Zamanlayıcıya bırakır ve dönüşte RAX sıfırdır |
| biz_exit ebx | 4 | EDI ile 32 bit sonuç verir ve dönmez |

Çağrılar int 0x80 üzerinden geçer. Bilinmeyen çağrı -38 döndürür.
factor.asm örneği PID ve saat değerlerini gönüllü görev değişimi öncesi ve
sonrasında karşılaştırır. Başarı durumunda 720 döndürür.

Yeni uygulamayı ISO içine dahil etmek için Actions paketleme adımına,
ci/iso.sh içindeki kopyalama listesine ve limine.conf modüllerine ekleyin.
Önyükleyicinin sunduğu .biz modülleri güvenilir kabul edilir. VFS üzerindeki
değiştirilmiş veya yabancı ikili dosyalar çalıştırılamaz. Her yeni modülü
ISO içine almadan önce inceleyin.

~~~text
apps
install factor.biz
run factor.biz
ps
uninstall factor.biz
~~~
