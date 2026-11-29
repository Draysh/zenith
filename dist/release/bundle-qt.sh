#!/bin/sh
# Gather the Qt the app was built against, so that a release runs where the
# system's Qt is older, or is not there at all:
#   bundle-qt.sh <the app's program> <folder>
# The folder is laid out as Qt's own is (lib/, lib/qt6/plugins,
# lib/qt6/qml), which is how Qt finds its plugins and QML modules from
# wherever its libraries are, with nothing set for it.
#
# Taken: the Qt libraries the app links, the plugins for a desktop (Wayland
# and X11), the QML modules the screens import, and whatever those need in
# turn. Left to the system: what every desktop has and what belongs to its
# hardware (the C library, graphics drivers, X11 and Wayland themselves,
# fonts, D-Bus), and mpv and SQLite, which the app asks the system for.
# So is what the system's own libraries use too, once they are loaded into
# the app (mpv brings in ffmpeg, and that much else): OpenSSL, the proxy
# and Kerberos libraries, zstd, brotli, libpng, xkbcommon. A copy from here
# would be the one they got, and one built elsewhere may not have what they
# need: Fedora's libssl does not start with Arch's libcrypto.
set -eu
app=$1
dest=$2
qml_source=$(dirname "$0")/../../app/qml

plugins=$(qmake6 -query QT_INSTALL_PLUGINS)
qml=$(qmake6 -query QT_INSTALL_QML)
libexecs=$(qmake6 -query QT_INSTALL_LIBEXECS)

# Libraries the system brings (by the start of their file names).
system='^(ld-linux-x86-64|libc|libm|libdl|libpthread|librt|libresolv|libutil|libgcc_s|libstdc\+\+)\.so
^lib(GL|EGL|GLX|GLdispatch|OpenGL|GLESv2|vulkan|drm|gbm)\.so
^lib(X11|X11-xcb|Xext|Xrender|ICE|SM|xcb|xcb-(shm|randr|render|shape|sync|xfixes|xkb|xinput|glx|dri2|dri3|present))\.so
^libwayland-(client|cursor|egl)\.so
^lib(fontconfig|freetype|harfbuzz|z|expat|dbus-1|glib-2\.0|gobject-2\.0|gio-2\.0|gmodule-2\.0|udev|systemd)\.so
^lib(proxy|gssapi_krb5|crypto|ssl)\.so
^lib(zstd|brotlicommon|brotlidec|brotlienc|png16|xkbcommon)\.so'

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$dest/lib/qt6/plugins" "$dest/lib/qt6/qml"

# The plugins a desktop needs, of those Qt itself comes with.
for plugin in \
    platforms/libqwayland.so platforms/libqxcb.so platforms/libqoffscreen.so \
    xcbglintegrations/libqxcb-egl-integration.so xcbglintegrations/libqxcb-glx-integration.so \
    wayland-shell-integration/libxdg-shell.so \
    wayland-decoration-client/libbradient.so \
    wayland-graphics-integration-client/libqt-plugin-wayland-egl.so \
    platforminputcontexts/libcomposeplatforminputcontextplugin.so \
    platforminputcontexts/libibusplatforminputcontextplugin.so \
    platformthemes/libqxdgdesktopportal.so \
    imageformats/libqjpeg.so imageformats/libqgif.so imageformats/libqico.so; do
    install -Dm755 "$plugins/$plugin" "$dest/lib/qt6/plugins/$plugin"
done

# The QML modules the screens import, and the ones those import: each
# module's own files, from the folder Qt keeps it in.
"$libexecs/qmlimportscanner" -rootPath "$qml_source" -importPath "$qml" |
    sed -n 's/^ *"path": "\(.*\)",\{0,1\}$/\1/p' | sort -u > "$work/modules"
test -s "$work/modules" || { echo "no QML module was found for $qml_source" >&2; exit 1; }
while read -r module; do
    case $module in "$qml"/*) ;; *) continue ;; esac
    to="$dest/lib/qt6/qml/${module#"$qml"/}"
    mkdir -p "$to"
    find "$module" -maxdepth 1 -type f -exec cp -p {} "$to/" \;
done < "$work/modules"

# The libraries: the app's Qt ones, then whatever each thing taken needs
# that the system does not bring, until nothing new turns up.
objdump -p "$app" | awk '$1 == "NEEDED" && $2 ~ /^libQt6/ { print $2 }' > "$work/wanted"
ldd "$app" > "$work/ldd"
: > "$work/todo"
while read -r name; do
    awk -v n="$name" '$1 == n && $3 ~ /^\// { print n, $3 }' "$work/ldd" >> "$work/todo"
done < "$work/wanted"
find "$dest/lib/qt6" -name '*.so' | sed 's/^/- /' >> "$work/todo"

: > "$work/done"
while [ -s "$work/todo" ]; do
    : > "$work/next"
    while read -r name file; do
        if [ "$name" != - ]; then
            grep -qxF "$name" "$work/done" && continue
            echo "$name" >> "$work/done"
            install -m755 "$file" "$dest/lib/$name"
        fi
        ldd "$file" > "$work/ldd"
        objdump -p "$file" | awk '$1 == "NEEDED" { print $2 }' | grep -vE "$system" |
            while read -r need; do
                found=$(awk -v n="$need" '$1 == n && $3 ~ /^\// { print $3; exit }' "$work/ldd")
                test -n "$found" || { echo "$file needs $need, which is not on this computer" >&2; exit 1; }
                echo "$need $found"
            done >> "$work/next"
    done < "$work/todo"
    mv "$work/next" "$work/todo"
done

echo "Qt for the release: $(wc -l < "$work/done") libraries, $(du -sh "$dest" | cut -f1)"
