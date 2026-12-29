#!/bin/sh
# Copy just the standalone component so QtTest does not need the app's
# registered Zenith module, which the adjacent Theme singleton imports.
set -eu
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp app/qml/VirtualRows.qml tests/qml/tst_virtualrows.qml "$scratch/"
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
if [ -z "${QMLTESTRUNNER:-}" ] && [ -x /usr/lib/qt6/bin/qmltestrunner ]; then
    QMLTESTRUNNER=/usr/lib/qt6/bin/qmltestrunner
fi
"${QMLTESTRUNNER:-qmltestrunner}" -input "$scratch"
