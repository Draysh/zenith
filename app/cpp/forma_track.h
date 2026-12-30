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
                                        double, bool, bool, bool, bool, unsigned, unsigned,
                                        const unsigned *, bool *);
}

// QML owns the input targets, focus rings, tooltips and accessible state.
class FormaTrack : public QQuickItem {
  Q_OBJECT
  QML_NAMED_ELEMENT(FormaTrack)
  Q_PROPERTY(bool painted READ painted NOTIFY paintedChanged)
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
          if (!supported)
            return FormaItem::Frame{};
          bool moving = false;
          auto pixels = forma_track_render(
              track, w, h, scale, dt, name.constData(),
              surface.isEmpty() ? nullptr : surface.constData(),
              volume, muted, reduced, moonrise, opaque, hover, down, colors, &moving);
          return FormaItem::Frame{pixels, moving};
        },
        [](FormaItem::Input, float, float, float) { return false; });
    // Notify only after the borrowed pixels were copied. The native control
    // stays in charge of all input even when its face is replaced.
    paint->setFrameStatus([this](bool ready) {
      if (ready != hasFrame) {
        hasFrame = ready;
        emit paintedChanged();
      }
    });
    paint->setAcceptedMouseButtons(Qt::NoButton);
    paint->setAcceptHoverEvents(false);
    paint->setActiveFocusOnTab(false);
  }
  ~FormaTrack() override {
    delete paint;
    forma_track_drop(track);
  }
  bool painted() const { return hasFrame; }
  QVariantMap state() const { return data; }
  void setState(const QVariantMap &next) {
    if (data == next)
      return;
    // Animation frames need only the prepared values, never a QVariantMap
    // walk or conversions of colours and UTF-8 strings.
    if (next.value("surface") != data.value("surface"))
      surface = next.value("surface").toString().toUtf8();
    data = next;
    // Only a gain row may omit its description. An empty skin must never
    // be interpreted as a mute button and a volume slider.
    supported = data.value("version").toDouble() == 1 &&
                (data.contains("surface")
                     ? !surface.isEmpty()
                     : data.contains("name") && data.contains("volume") &&
                           data.contains("muted"));
    name = data.value("name").toString().toUtf8();
    int i = 0;
    for (auto k : {"bg", "text", "dim", "line", "face", "action", "record"})
      colors[i++] = data.value(k).value<QColor>().rgb() & 0xffffff;
    volume = data.value("volume").toDouble();
    muted = data.value("muted").toBool();
    reduced = data.value("reduced").toBool();
    moonrise = data.value("moonrise").toBool();
    opaque = data.value("reduceTransparency").toBool();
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
  void paintedChanged();

protected:
  void geometryChange(const QRectF &r, const QRectF &old) override {
    QQuickItem::geometryChange(r, old);
    paint->setSize(r.size());
  }

private:
  bool hasFrame = false, supported = false;
  QVariantMap data;
  QByteArray name, surface;
  unsigned colors[7]{};
  double volume = 0;
  bool muted = false, reduced = false, moonrise = false, opaque = false;
  unsigned hover = 0, down = 0;
  void *track = forma_track_new();
  FormaItem *paint;
};
