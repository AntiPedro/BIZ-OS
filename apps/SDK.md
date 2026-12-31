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

## v0.19 geliştirme dalı

`int 0x80` çağrılarında RAX hem çağrı numarasını hem sonucu taşır.

- 5 ile RDI içindeki etkin kullanıcı PID’sine ESI içindeki 32 bit sözcüğü gönder. Başarıda 0, bulunamayan veya çekirdeğe ait hedefte -3, dolu kuyrukta -11 döner.
- 6 ile kendi kuyruğundan en eski sözcüğü al. Sonuç 64 bite sıfırla genişletilir. Boş kuyruk -11 döndürür.
- Her süreç en çok sekiz sözcük bekletebilir. Çağrılar beklemez. Gönderen kimliği doğrulanmadığından iletiler yetki kanıtı olarak kullanılamaz.

`priority PID 1` varsayılan zaman dilimini geri yükler. En büyük ağırlık 4’tür. Bu ayar tek işlemcideki kesme dilimlerini etkiler.

### Mesaj kuyruğu

- Çağrı 7 kendi kuyruğunun bekleyen mesaj sayısını EAX içinde ve sınırını RAX üst 32 bitinde döndürür.
- Çağrı 8 kendi sınırını RDI ile 1–8 arasında ayarlar. Başarı 0, geçersiz değer -22, bekleyen mesaj sayısından küçük sınır -16 döndürür. Mesajlar korunur. Yeni süreçlerin varsayılan sınırı 8'dir.

Tasarımda [XNU port durum alanları](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/port.h) incelendi. Bız OS süreç başına tek kuyruk kullanır. Mach port hakları ve Mach ABI uyumluluğu yoktur.

## v0.25 geliştirme dalı

`int 0x80` ile çağrı numarası RAX içinde verilir. PID alanları 64 bittir.

- 9 alıcının kutusunu kısıtlar ve önceki gönderim izinlerini sıfırlar. Bekleyen mesajları silmez. İlk durum v0.19 ile uyumluluk için açıktır.
- 10 alıcının kutusu için RDI içindeki kullanıcı PID’sine izin tanımlar. RSI 0 iptal, 1 kalıcı gönderim, 2 tek gönderim anlamına gelir. Başarı 0, geçersiz mod -22, geçersiz hedef -3 döndürür. Önce 9 ile erişimi sınırla.
- 5 kısıtlı kutuda izinsiz gönderime -13 döndürür. Kaynak PID çekirdek tarafından eklenir. Dolu kuyruk tek kullanımlık hakkı tüketmez. Süreç kendi kutusuna gönderebilir.
- 11 başarıyla alınan son mesajın kaynak PID’sini döndürür. İlk okumadan önce 0 döner. Boş kuyrukta başarısız okuma bu değeri değiştirmez.

0x401000 adresindeki 4096 baytlık veri alanı başlangıçta ortak sıfır sayfasını okur. İlk yazmada çekirdek sürecin özel, çalıştırılamaz sayfasını bağlar. Kod 0x400000 adresinde salt okunur kalır.
