#!/bin/sh
# Linux, Qt Quick OpenGL. Run on a private X display or a quiet desktop.
set -eu
binary=$(realpath "${1:?pass the zenith-clips executable}")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export HOME="$scratch/home" ZENITH_TEST_DIR="$scratch/profile" ZENITH_SOCKET="$scratch/no-daemon.sock"
mkdir -p "$HOME" "$scratch/generic" "$ZENITH_TEST_DIR/Videos/Clips/Test"
clip="$ZENITH_TEST_DIR/Videos/Clips/Test/recovery.mp4"
ffmpeg -nostdin -v error -f lavfi -i testsrc2=size=480x270:rate=30 -t 9 -c:v libx264 -preset ultrafast "$clip"

# Use a test-only Qt plugin so the shipping application needs no window
# control hooks. A software Qt Quick backend cannot exercise libmpv.
cp tests/graphics-recovery.cpp "$scratch/"
cd "$scratch"
echo '{"Keys":["zenith-recovery"]}' > recovery.json
"$(pkg-config --variable=libexecdir Qt6Core)/moc" $(pkg-config --cflags Qt6Quick) graphics-recovery.cpp -o recovery.moc
c++ -std=c++20 -shared -fPIC graphics-recovery.cpp $(pkg-config --cflags --libs Qt6Quick) -o generic/librecovery.so
unset QT_QUICK_BACKEND
QT_PLUGIN_PATH="$scratch" QT_QPA_GENERIC_PLUGINS=zenith-recovery timeout 30 "$binary" \
    --forma-demo --forma-editor --system-frame --size 1280x840 --open "$clip"
test -f passed
