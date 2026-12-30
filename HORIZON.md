# Bız OS v0.19 geliştirme dalı

Bu dalın başlangıcı d192bde. Derleme ve çalışma sonuçları GitHub Actions üzerinden doğrulanmalıdır.

## Bellek ve dosyalar

Açılışta 16 MiB eşlenir. Tahsisçinin taradığı alan 1 MiB ile başlar ve gerektiğinde iki katına çıkar. Büyük tahsisler bitişik 64 KiB blokları gerektirir. Parçalanma nedeniyle toplam boş alan yeterli olsa bile istek reddedilebilir. `heap` üç değeri bayt cinsinden gösterir.

`df` RAM dosyalarının toplamını ve gerekli kayıt sektörlerini gösterir. 48 düğüm ve 2 MiB içerik kotası vardır. Dosya başına üst sınır 192 KiB. .biz ve duvar kâğıdı kayıtlarının daha küçük ayrı sınırları korunur.

Sanal disk kayıt biçimi 2, her düğüm için bir sektör ve içerik için gereken 512 baytlık sektörleri kullanır. Ayrılmış 432 sektör aşılırsa kayıt reddedilir. Çöp kutusu da hesaba katılır. Eski 0 ve 1 biçimleri okunabilir. Eski kernel yeni kaydı okuyamaz. Disk bağlanmayan oturumda dosyalar geçicidir.

## Bız Çizim

F5 ile başlatıcıda Çizim’i ara. Renk seç ve sol düğmeyi basılı tutarak çiz. Z son değişikliği geri alır veya yineler. Backspace tuvali temizler. Enter veya Ctrl+S kök dizine yeni bir 200×110 PPM kaydeder. Fotoğraflar üzerinden açılabilir. Çizim içinde mevcut dosyayı yükleme ve katman desteği yoktur.

## Doğrulama

CI açılışta sayfa sınırlarını, çok bloklu tahsisi ve serbest bırakmayı denetler. Scheduler profili zaman dilimlerini, kuyruk sınırlarını, Ring 3 çağrılarını ve çizim kaydını denetler. Disk profili büyük dosya ve çöp kutusu geri yüklemesini sınar. Masaüstü testi uygulamayı açıp kaydetme olayını bekler. Gerçek kullanıcılar arası mesaj alışverişi ve eski diskten geçiş ayrıca doğrulanmalıdır.
