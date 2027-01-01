#pragma once

#include "landscape.h"

#include <QtGui/QColor>
#include <QtGui/QImage>
#include <QtQml/QQmlApplicationEngine>
#include <QtQuick/QQuickImageProvider>

namespace cct {

// A narrow, cached strip tiles across the window. Keep it independent of
// window size so dragging a corner never regenerates the texture.
class Backdrop final : public QQuickImageProvider {
public:
  Backdrop() : QQuickImageProvider(QQuickImageProvider::Image) {}

  QImage requestImage(const QString &id, QSize *size, const QSize &) override {
    const auto stops = id.split('/');
    if (stops.size() != 3) return {};
    const QColor base("#" + stops[0]), glow("#" + stops[1]), shade("#" + stops[2]);
    if (!base.isValid() || !glow.isValid() || !shade.isValid()) return {};
    QImage strip(256, 2048, QImage::Format_RGB32);
    if (size) *size = strip.size();
    if (strip.isNull()) return {};

    // Use the same threshold for RGB to avoid coloured speckles. Each
    // row samples all 256 thresholds once in a stable shuffled order.
    unsigned seed = 17;
    for (int y = 0; y < strip.height(); ++y) {
      const double t = (y + 0.5) / strip.height();
      const QColor a = t < .21 ? base : t < .56 ? glow : shade;
      const QColor b = t < .21 ? glow : t < .56 ? shade : base;
      const double f = t < .21 ? t / .21 : t < .56 ? (t - .21) / .35 : (t - .56) / .44;
      auto *row = reinterpret_cast<QRgb *>(strip.scanLine(y));
      for (int x = 0; x < strip.width(); ++x) {
        const double threshold = (x + .5) / strip.width();
        auto channel = [=](int start, int end) {
          return int(start + (end - start) * f + threshold);
        };
        seed = 1664525u * seed + 1013904223u;
        const int j = int(((seed >> 16) * unsigned(x + 1)) >> 16);
        if (j != x) row[x] = row[j];
        row[j] = qRgb(channel(a.red(), b.red()), channel(a.green(), b.green()),
                      channel(a.blue(), b.blue()));
      }
    }
    return strip;
  }
};

inline void registerBackdrop(QQmlApplicationEngine &engine) {
  engine.addImageProvider("backdrop", new Backdrop);
  engine.addImageProvider("moonrise", new Landscape);
}

} // namespace cct
