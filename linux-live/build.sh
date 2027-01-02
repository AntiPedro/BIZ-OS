#!/bin/bash
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y live-build debootstrap ca-certificates
mkdir image
cd image
lb config --mode debian --distribution trixie --architectures amd64 \
  --binary-images iso-hybrid --debian-installer none \
  --iso-volume BIZ_LIVE --iso-application "Biz OS Linux Live" \
  --bootappend-live "boot=live components username=biz hostname=biz-os locales=tr_TR.UTF-8 keyboard-layouts=tr quiet" \
  --mirror-bootstrap https://deb.debian.org/debian \
  --mirror-chroot https://deb.debian.org/debian
mkdir -p config/bootloaders
cp ../linux-live/splash.svg config/bootloaders/
cat > config/package-lists/biz.list.chroot <<'EOF'
live-boot live-config live-config-systemd systemd-sysv systemd-zram-generator locales keyboard-configuration
network-manager x11-xserver-utils iproute2 ca-certificates tzdata
dunst libnotify-bin i3lock pulseaudio pulseaudio-utils pavucontrol alsa-utils espeak-ng gnome-software packagekit mesa-utils
xorg lightdm lightdm-gtk-greeter openbox tint2 feh dbus-x11 python3-xdg
fonts-noto-core papirus-icon-theme arc-theme lxappearance
python3-gi python3-gi-cairo gir1.2-gtk-3.0 picom python3-pil
pcmanfm mousepad firefox-esr xterm galculator htop scrot
gir1.2-wnck-3.0 gir1.2-vte-2.91 xfce4-terminal python3-xlib xdotool x11-utils
mpv file-roller evince ristretto xfce4-taskmanager gnome-contacts
gnome-clocks gnome-calendar cheese gnome-maps gnome-weather
synaptic baobab deja-dup zenity fonts-inter arandr xvfb xauth
EOF
root=config/includes.chroot
home=$root/etc/skel
mkdir -p "$root/usr/share/biz" "$home/.config/openbox" "$home/.config/gtk-3.0" "$root/etc/lightdm/lightdm.conf.d"
cp ../baker-beach.jpg ../Baker-Beach.md ../strait.png "$root/usr/share/biz/"
cp ../glass.so "$root/usr/share/biz/libglass.so"
mkdir -p "$root/usr/share/doc/biz-clisse"
cp ../Clisse/{LICENSE,README.md} "$root/usr/share/doc/biz-clisse/"
cp ../linux-live/{glass,windows,backdrop,organizer,viewers,activation,appearance,transitions,preferences}.py "$root/usr/share/biz/"
cp ../linux-live/{shell,apps,content,theme,utilities,suite,sound}.py ../linux-live/style.css "$root/usr/share/biz/"
cp ../linux-live/{desktop,menus,documents,pins,network}.py "$root/usr/share/biz/"
cp ../linux-live/{assistant,conversation,health,sentez}.py "$root/usr/share/biz/"
cp ../linux-live/{operations,browser,widgets,services,panels}.py "$root/usr/share/biz/"
mkdir -p "$root/etc/NetworkManager/conf.d" "$root/usr/local/bin"
mkdir -p "$root/etc/udev/rules.d" "$root/etc/systemd"
# Compressed anonymous pages in guest memory only, without a backing drive.
printf '[zram0]\nzram-size = min(ram / 2, 2048)\n' > "$root/etc/systemd/zram-generator.conf"
echo 'SUBSYSTEM=="virtio-ports", ATTR{name}=="org.biz.dock-test", MODE="0222", SYMLINK+="biz-dock-test"' > "$root/etc/udev/rules.d/85-biz-dock-test.rules"
echo 'SUBSYSTEM=="virtio-ports", ATTR{name}=="org.biz.performance", MODE="0220", GROUP="video", TAG+="uaccess", SYMLINK+="biz-performance"' >> "$root/etc/udev/rules.d/85-biz-dock-test.rules"
printf '[connectivity]\nenabled=false\n' > "$root/etc/NetworkManager/conf.d/80-biz.conf"
cat > "$root/usr/local/bin/biznet" <<'EOF'
#!/bin/sh
if python3 /usr/share/biz/network.py; then
    printf '\033[42m%-46s\033[0m\n' " Bız OS · DNS + HTTPS OK " " example.com " " "
else
    exit 1
fi
EOF
chmod +x "$root/usr/local/bin/biznet"
ln -s biznet "$root/usr/local/bin/bnet"
cp -r ../tahoe ../LICENSE ../GoldenGate ../layout.json ../linux-live/dock.py "$root/usr/share/biz/"
cp ../linux-live/browser-check.html "$root/usr/share/biz/"
cat > "$root/usr/local/bin/biz-web-check" <<'EOF'
#!/bin/sh
exec firefox-esr -profile "$HOME/.config/biz-browser" -new-window file:///usr/share/biz/browser-check.html
EOF
chmod +x "$root/usr/local/bin/biz-web-check"
cp ../linux-live/autostart "$home/.config/openbox/"
mkdir -p "$home/.config/biz-browser/chrome"
cp ../linux-live/userChrome.css "$home/.config/biz-browser/chrome/"
printf '%s\n' 'user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);' > "$home/.config/biz-browser/user.js"
chmod +x "$home/.config/openbox/autostart"
cp ../linux-live/*.tint2rc "$home/.config/"
sed -i "s/^panel_size = 100% .*/panel_size = 100% $(sed -n 's/^pub const BAR:i32=\([0-9]*\);/\1/p' ../layout.rs)/" "$home/.config/top.tint2rc"
mkdir -p "$root/usr/local/share/applications"
while read -r cmd icon label; do
  entry="/usr/local/share/applications/biz-$cmd.desktop"
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s\nIcon=%s\n' "$label" "$cmd" "$icon" > "$root$entry"
  echo "launcher_item_app = $entry" >> "$home/.config/dock.tint2rc"
done <<'APPS'
pcmanfm system-file-manager Dosyalar
firefox-esr web-browser Firefox
mousepad accessories-text-editor Metin Düzenleyici
galculator accessories-calculator Hesap Makinesi
xterm utilities-terminal Terminal
lxappearance preferences-desktop-theme Görünüm
APPS
printf '[Seat:*]\nuser-session=openbox\n' > "$root/etc/lightdm/lightdm.conf.d/20-biz.conf"
printf '[Settings]\ngtk-theme-name=Arc-Dark\ngtk-icon-theme-name=Papirus-Dark\ngtk-font-name=Noto Sans 10\n' > "$home/.config/gtk-3.0/settings.ini"
printf 'gtk-theme-name="Arc-Dark"\ngtk-icon-theme-name="Papirus-Dark"\n' > "$home/.gtkrc-2.0"
cat > "$home/.config/openbox/menu.xml" <<'EOF'
<openbox_menu xmlns="http://openbox.org/3.4/menu">
  <menu id="root-menu" label="Bız OS">
    <item label="Bız OS Hakkında"><action name="Execute"><command>python3 /usr/share/biz/dock.py --about</command></action></item>
    <item label="Dosyalar"><action name="Execute"><command>python3 /usr/share/biz/apps.py files</command></action></item>
    <item label="Terminal"><action name="Execute"><command>/usr/local/bin/biz-terminal</command></action></item>
    <item label="Görünüm"><action name="Execute"><command>python3 /usr/share/biz/apps.py settings</command></action></item>
    <item label="Görevler"><action name="Execute"><command>xterm -e htop</command></action></item>
    <item label="Kapat"><action name="Execute"><command>systemctl poweroff</command></action></item>
  </menu>
</openbox_menu>
EOF
mkdir -p config/hooks/live
cp ../linux-live/check.py "$root/usr/share/biz/"
cat > config/hooks/live/0900-biz.hook.chroot <<'HOOK'
#!/bin/sh
set -eu
sed '/<keyboard>/a\
  <keybind key="C-A-t"><action name="Execute"><command>xterm -bg "#111827" -fg white -title "Bız OS"</command></action></keybind>' \
  /etc/xdg/openbox/rc.xml > /etc/skel/.config/openbox/rc.xml
grep -q 'C-A-t' /etc/skel/.config/openbox/rc.xml
python3 /usr/share/biz/theme.py
command -v nmcli
command -v pactl
command -v parec
command -v paplay
command -v aplay
command -v arecord
command -v espeak-ng
systemctl enable NetworkManager.service
command -v xfce4-terminal
test -x /usr/local/bin/biz-terminal
python3 -m compileall -q -x '/check.py$' /usr/share/biz
tmp_home=$(mktemp -d)
HOME="$tmp_home" LANG=C.UTF-8 xvfb-run -a python3 /usr/share/biz/check.py
rm -f /usr/share/biz/check.py
cp -L /etc/os-release /etc/biz-release
sed -i 's/^NAME=.*/NAME="Bız OS"/;s/^PRETTY_NAME=.*/PRETTY_NAME="Bız OS Linux Live"/;s/^ID=.*/ID=biz-os\nID_LIKE=debian/' /etc/biz-release
mv -f /etc/biz-release /etc/os-release
printf 'Bız OS Linux Live \\n \\l\n' > /etc/issue
printf 'Bız OS Linux Live\n' > /etc/issue.net
HOOK
chmod +x config/hooks/live/0900-biz.hook.chroot
cat > config/hooks/live/0990-boot.hook.binary <<'HOOK'
#!/bin/sh
set -eu
# Apply after live-build generates GRUB menus and before ISO creation.
# live-build runs binary hooks inside binary/.
cfg=boot/grub/grub.cfg
test -s "$cfg"
test -s boot/grub/splash.png
# Keep the default ISO ephemeral. Only enable /home when GRUB finds our volume.
sed -i '/^[[:space:]]*linux[[:space:]].*boot=live/s/$/ $biz_home_args/' "$cfg"
grep -q 'boot=live.*[$]biz_home_args' "$cfg"
sed -i '1i set biz_home_args=""\ninsmod ext2\nif search --no-floppy --label --set=bizvol BIZHOME; then\n  set biz_home_args="persistence persistence-storage=filesystem persistence-label=BIZHOME"\nfi' "$cfg"
sed -i 's/Live system/Bız OS Linux Live/g;s/Utilities\.\.\./Araçlar.../g;s/fail-safe mode/güvenli mod/g' "$cfg"
grep -q 'Bız OS Linux Live' "$cfg"
for menu in isolinux/*.cfg; do
    [ -f "$menu" ] || continue
    sed -i 's/Live system/Biz OS Linux Live/g;s/Debian GNU\/Linux/Biz OS Linux/g' "$menu"
done
cat >> "$cfg" <<'GRUB'

set default=0
set timeout_style=menu
set timeout=3
GRUB
HOOK
chmod +x config/hooks/live/0990-boot.hook.binary
lb build
grep -qx 'set timeout=3' binary/boot/grub/grub.cfg
cp live-image-amd64.hybrid.iso ../biz-linux.iso
