#pragma once

#include <QtCore/QtMath>
#include <QtGui/QColor>
#include <QtGui/QImage>
#include <QtGui/QLinearGradient>
#include <QtGui/QPainter>
#include <QtGui/QPainterPath>
#include <QtGui/QRadialGradient>
#include <QtQuick/QQuickImageProvider>

#include <algorithm>
#include <cmath>
#include <functional>
#include <mutex>

namespace cct {

// The Moonrise cover: its moon and its satin, in the user's own colour. A
// port of `lake.js` in the Forma library, line for line, so the two stay the
// same picture. Everything here is drawn once per size and colour, off the
// window's thread, and kept as an image. Nothing of it runs while the window
// draws.
//
//   image://moonrise/satin/<accent>/<background>
//   image://moonrise/moon/<accent>/<background>
//   image://moonrise/veil/<accent>/<background>
//   image://moonrise/scrim/<accent>/<background>
class Landscape final : public QQuickImageProvider {
public:
  Landscape() : QQuickImageProvider(QQuickImageProvider::Image, ForceAsynchronousImageLoading) {}

  QImage requestImage(const QString &id, QSize *size, const QSize &asked) override {
    const auto parts = id.split('/');
    if (parts.size() != 3) return {};
    const QColor accent("#" + parts[1]), ground("#" + parts[2]);
    if (!accent.isValid() || !ground.isValid()) return {};
    const QSize to(std::clamp(asked.width(), 16, 3840), std::clamp(asked.height(), 16, 2160));
    QImage picture(to, QImage::Format_ARGB32_Premultiplied);
    if (picture.isNull()) return {};
    picture.fill(Qt::transparent);
    if (parts[0] == "satin") satin(picture, tint(accent), ground);
    else if (parts[0] == "moon") moon(picture, tint(accent));
    else if (parts[0] == "veil") veil(picture, ground);
    else if (parts[0] == "scrim") scrim(picture, ground);
    else return {};
    if (size) *size = picture.size();
    return picture;
  }

private:
  using Tint = std::function<QColor(double gain, double white, double alpha)>;

  struct Random {
    quint32 seed;
    double operator()() {
      seed = seed * 1664525u + 1013904223u;
      return seed / 4294967296.0;
    }
  };

  // A dark accent is lifted: cloth and moon need some light to be seen by.
  static Tint tint(const QColor &accent) {
    std::array<double, 3> c{double(accent.red()), double(accent.green()), double(accent.blue())};
    const double peak = std::max({c[0], c[1], c[2]});
    if (peak < 170)
      for (double &v : c) v += (170 - peak) * (.45 + .55 * v / (peak ? peak : 1));
    return [c](double gain, double white, double alpha) {
      const auto channel = [&](double v) { return std::clamp(int(std::lround(v * gain + white)), 0, 255); };
      return QColor(channel(c[0]), channel(c[1]), channel(c[2]), std::clamp(int(std::lround(alpha * 255)), 0, 255));
    };
  }

  // Each fold is a family of long warp threads. Their spacing tightens where
  // the fabric turns away from the light.
  static void satin(QImage &to, const Tint &color, const QColor &ground) {
    const double w = to.width(), h = to.height(), top = .64, start = .29;
    const double width = w * (1 - start);
    Random rand{17};
    static constexpr double folds[4][5] = {
        {.24, .31, -.27, .065, -.25}, {.07, -.04, .24, -.09, -.13}, {.18, .04, .22, -.13, .11}, {.35, .05, .31, .06, -.035}};
    QPainter p(&to);
    p.setRenderHint(QPainter::Antialiasing);
    p.translate(start * w, top * h);
    for (int index = 0; index < 4; ++index) {
      const auto [a, b, c, d, e] = folds[index];
      const double depth = index == 0 ? .73 : .45, crest = index % 2 ? .43 : .57;
      const int steps = int(std::ceil(depth * h));
      QLinearGradient light(0, 0, width, 0);
      light.setColorAt(0, color(.1, 6, 0));
      light.setColorAt(.16, color(.22, 13, .44));
      light.setColorAt(crest - .1, color(.45, 11, .81));
      light.setColorAt(crest, color(.97, 64, 1));
      light.setColorAt(crest + .15, color(.59, 20, .75));
      light.setColorAt(1, color(.92, 27, .87));
      const auto curve = [&, a = a, b = b, c = c, d = d, e = e](double t) {
        QPainterPath path(QPointF(0, h * (a + t)));
        path.cubicTo(width * .24, h * (b + t * .52), width * .43, h * (c + t * 1.38), width * .67, h * (d + t * .61));
        path.cubicTo(width * .79, h * (d + (d - c) * .5 + t * .22), width * .9, h * (e + t * 1.22), width, h * (e + t * .76));
        return path;
      };
      QPainterPath cloth = curve(0);
      cloth.lineTo(width, h);
      cloth.lineTo(0, h);
      cloth.closeSubpath();
      // The cloth hides what is behind it, but comes out of nothing on the
      // left, where words may stand.
      QLinearGradient body(0, 0, width, 0);
      QColor none = ground;
      none.setAlpha(0);
      body.setColorAt(0, none);
      body.setColorAt(.22, ground);
      p.setOpacity(1);
      p.fillPath(cloth, body);
      for (int i = 0; i < steps; ++i) {
        const double t = depth * i / steps;
        const auto peak = [t](double x, double s) { return std::exp(-std::abs(t - x) * s); };
        const double shine = .64 * peak(.012, 64) + .28 * peak(.058, 49) + .092 * peak(.18, 22);
        const double strength = i == 0 ? 1 : shine * (.5 + rand() * .65);
        if (strength < .004) continue;
        p.setOpacity(std::min(1.0, strength));
        p.setPen(QPen(QBrush(light), i == 0 ? 1.25 : 1.75));
        p.drawPath(curve(t));
      }
    }
    p.resetTransform();
    p.setOpacity(1);
    // It sinks into the page below.
    QLinearGradient fade(0, top * h, 0, h);
    fade.setColorAt(0, Qt::black);
    fade.setColorAt(1, Qt::transparent);
    p.setCompositionMode(QPainter::CompositionMode_DestinationIn);
    p.fillRect(QRectF(0, top * h, w, h - top * h), fade);
  }

  // A fixed plate of lunar relief, with the same grain at every accent.
  static const QImage &relief() {
    static QImage plate;
    static std::once_flag once;
    std::call_once(once, [] {
      constexpr int side = 768;
      Random rand{132};
      plate = QImage(side, side, QImage::Format_ARGB32_Premultiplied);
      plate.fill(QColor("#777777"));
      QPainter p(&plate);
      p.setRenderHint(QPainter::Antialiasing);
      p.setRenderHint(QPainter::SmoothPixmapTransform);
      for (const int cells : {6, 14, 30, 64, 126, 256, 512, 768}) {
        QImage layer(cells, cells, QImage::Format_RGB32);
        for (int y = 0; y < cells; ++y) {
          auto *row = reinterpret_cast<QRgb *>(layer.scanLine(y));
          for (int x = 0; x < cells; ++x) {
            const int v = int(rand() * 255);
            row[x] = qRgb(v, v, v);
          }
        }
        p.setOpacity(cells == side ? .24 : .27);
        p.drawImage(QRectF(0, 0, side, side), layer);
      }
      p.setOpacity(1);
      for (int i = 0; i < 1800; ++i) {
        const double x = rand() * 2 - 1, y = rand() * 2 - 1, inside = 1 - x * x - y * y;
        if (inside <= 0) continue;
        const double radius = .45 + std::pow(rand(), 7) * 11, angle = std::atan2(y, x) + .68;
        p.save();
        p.translate(384 + x * 384, 384 + y * 384);
        p.rotate(qRadiansToDegrees(std::atan2(y, x)));
        p.scale(std::sqrt(inside), 1);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(16, 16, 16, 64));
        p.drawEllipse(QPointF(0, 0), radius, radius);
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(QColor(255, 255, 255, 107), .85));
        p.drawArc(QRectF(-radius, -radius, 2 * radius, 2 * radius), int(qRadiansToDegrees(angle - .96) * 16), int(qRadiansToDegrees(1.92) * 16));
        p.restore();
      }
    });
    return plate;
  }

  // The disc takes the middle half of its picture; its glow the rest.
  static void moon(QImage &to, const Tint &color) {
    const double side = std::min(to.width(), to.height()), r = side / 4;
    const int size = std::max(8, int(std::ceil(2 * r)));
    QImage disc(size, size, QImage::Format_ARGB32_Premultiplied);
    disc.fill(Qt::transparent);
    {
      QPainter p(&disc);
      p.setRenderHint(QPainter::Antialiasing);
      p.setRenderHint(QPainter::SmoothPixmapTransform);
      p.scale(size / 2., size / 2.);
      p.translate(1, 1);
      const QRectF all(-1, -1, 2, 2);
      QRadialGradient shade(QPointF(-.36, .34), 1.52);
      for (const auto &[t, gain, white] : {std::array<double, 3>{0, .01, 4}, {.44, .05, 5}, {.57, .14, 3}, {.66, .53, 1}, {.75, .97, 0}, {.9, 1.2, 12}, {1, 1.45, 69}})
        shade.setColorAt(t, color(gain, white, 1));
      p.fillRect(all, shade);
      p.setCompositionMode(QPainter::CompositionMode_Overlay);
      p.drawImage(all, relief());
      p.drawImage(all, relief());
      p.setCompositionMode(QPainter::CompositionMode_SourceOver);
      QRadialGradient rim(QPointF(0, 0), 1);
      rim.setColorAt(.81, color(.9, 10, 0));
      rim.setColorAt(.81 + .19 * .85, color(1, 10, .15));
      rim.setColorAt(1, color(1, 50, .88));
      p.fillRect(all, rim);
      QLinearGradient edge(-.7, .7, .7, -.7);
      edge.setColorAt(0, color(.65, 0, .12));
      edge.setColorAt(.7, color(1, 64, .55));
      edge.setColorAt(1, color(.65, 207, 1));
      p.setPen(QPen(QBrush(edge), 7. / size));
      p.setBrush(Qt::NoBrush);
      p.drawEllipse(QPointF(0, 0), 1, 1);
      // Cut to a circle with a soft edge.
      QImage round(size, size, QImage::Format_ARGB32_Premultiplied);
      round.fill(Qt::transparent);
      QPainter cut(&round);
      cut.setRenderHint(QPainter::Antialiasing);
      cut.setPen(Qt::NoPen);
      cut.setBrush(Qt::black);
      cut.drawEllipse(QRectF(0, 0, size, size));
      cut.end();
      p.resetTransform();
      p.setCompositionMode(QPainter::CompositionMode_DestinationIn);
      p.drawImage(0, 0, round);
    }
    QPainter p(&to);
    const QPointF middle(to.width() / 2., to.height() / 2.);
    QRadialGradient glow(middle, r * 1.85);
    const double from = .95 / 1.85;
    for (const auto &[t, alpha] : {std::pair{0., .54}, {.075, .23}, {.3, .085}, {1., 0.}})
      glow.setColorAt(from + (1 - from) * t, color(.96, 0, alpha));
    p.fillRect(to.rect(), glow);
    p.drawImage(QPointF(middle.x() - size / 2., middle.y() - size / 2.), disc);
  }

  // What controls stand on over a video: dark along its foot and its head.
  static void scrim(QImage &to, const QColor &ground) {
    Random rand{31};
    for (int y = 0; y < to.height(); ++y) {
      const double v = (y + .5) / to.height();
      const double foot = std::pow(std::clamp((v - .6) / .32, 0., 1.), 1.2), head = std::pow(std::clamp(1 - v / .2, 0., 1.), 1.5);
      auto *row = reinterpret_cast<QRgb *>(to.scanLine(y));
      for (int x = 0; x < to.width(); ++x) {
        const int alpha = std::clamp(int((.9 * foot + .74 * head) * 255 + rand()), 0, 255);
        row[x] = qPremultiply(qRgba(ground.red(), ground.green(), ground.blue(), alpha));
      }
    }
  }

  // What lets a picture come out of the page: covered on the left, where the
  // title stands, and at the foot. One threshold per pixel, as the window's
  // backdrop has, so a dark page shows no bands.
  static void veil(QImage &to, const QColor &ground) {
    const auto ease = [](double x) { x = std::clamp(x, 0., 1.); return x * x * (3 - 2 * x); };
    Random rand{29};
    for (int y = 0; y < to.height(); ++y) {
      const double v = (y + .5) / to.height();
      auto *row = reinterpret_cast<QRgb *>(to.scanLine(y));
      for (int x = 0; x < to.width(); ++x) {
        const double u = (x + .5) / to.width();
        const double left = 1 - ease((u - .2) / .42), foot = ease((v - .5) / .5), head = .86 * (1 - ease(v / .26));
        const double cover = 1 - (1 - left) * (1 - foot) * (1 - head);
        const int alpha = std::clamp(int(cover * 255 + rand()), 0, 255);
        row[x] = qPremultiply(qRgba(ground.red(), ground.green(), ground.blue(), alpha));
      }
    }
  }
};

} // namespace cct
