#pragma once
#include "forma_item.h"
#include <QtCore/QVariantMap>
#include <QtGui/QColor>

extern "C" {
bool forma_layout(float, float, unsigned, float *);
void *forma_track_new();
void forma_track_drop(void *);
const unsigned char *forma_track_render(void *, unsigned, unsigned, float,
                                        float, const char *, const char *,
                                        double, bool, bool, unsigned, unsigned,
                                        const unsigned *, bool *);
}

// QML owns the input targets, focus rings, tooltips and accessible state.
class FormaTrack : public QQuickItem {
  Q_OBJECT
  QML_NAMED_ELEMENT(FormaTrack)
  Q_PROPERTY(QVariantMap state READ state WRITE setState NOTIFY stateChanged)
public:
  Q_INVOKABLE QVariantList layoutFor(float width, float height, unsigned tracks) const {
    float bounds[16];
    QVariantList result;
    if (forma_layout(width, height, tracks, bounds)) {
      for (int i = 0; i < 16; i += 4)
        result.append(QRectF(bounds[i], bounds[i+1], bounds[i+2], bounds[i+3]));
    }
    return result;
  }
  explicit FormaTrack(QQuickItem *parent = nullptr) : QQuickItem(parent) {
    paint = new FormaItem(
        this,
        [this](int w, int h, float scale, float dt) {
          if (data.isEmpty())
            return FormaItem::Frame{};
          bool moving = false;
          auto pixels = forma_track_render(
              track, w, h, scale, dt, name.constData(), surface.constData(),
              volume, muted, reduced, hover, down, colors, &moving);
          return FormaItem::Frame{pixels, moving};
        },
        [](FormaItem::Input, float, float, float) { return false; });
    paint->setAcceptedMouseButtons(Qt::NoButton);
    paint->setAcceptHoverEvents(false);
    paint->setActiveFocusOnTab(false);
  }
  ~FormaTrack() override {
    delete paint;
    forma_track_drop(track);
  }
  QVariantMap state() const { return data; }
  void setState(const QVariantMap &next) {
    if (data == next)
      return;
    // Animation frames need only the prepared values, never a QVariantMap
    // walk or conversions of colours and UTF-8 strings.
    if (next.value("surface") != data.value("surface"))
      surface = next.value("surface").toString().toUtf8();
    data = next;
    name = data.value("name").toString().toUtf8();
    int i = 0;
    for (auto k : {"bg", "text", "dim", "line", "face", "action", "record"})
      colors[i++] = data.value(k).value<QColor>().rgb() & 0xffffff;
    volume = data.value("volume").toDouble();
    muted = data.value("muted").toBool();
    reduced = data.value("reduced").toBool();
    hover = data.value("hover").toUInt();
    const unsigned previousDown = down;
    down = data.value("down").toUInt();
    // Preserve both edges of a fast click even between two frame syncs.
    if (previousDown != down)
      paint->redraw();
    else
      paint->polish();
    emit stateChanged();
  }
signals:
  void stateChanged();

protected:
  void geometryChange(const QRectF &r, const QRectF &old) override {
    QQuickItem::geometryChange(r, old);
    paint->setSize(r.size());
  }

private:
  QVariantMap data;
  QByteArray name, surface;
  unsigned colors[7]{};
  double volume = 0;
  bool muted = false, reduced = false;
  unsigned hover = 0, down = 0;
  void *track = forma_track_new();
  FormaItem *paint;
};
