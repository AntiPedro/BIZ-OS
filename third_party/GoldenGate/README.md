# Golden Gate kaynak dökümü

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
