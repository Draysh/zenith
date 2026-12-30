#pragma once
#include <QtCore/QElapsedTimer>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtGui/QAccessible>
#include <QtGui/QImage>
#include <QtQml/QQmlEngine>
#include <QtQuick/QQuickPaintedItem>
#include <functional>

// The panel owns its Rust data. Callbacks run on the GUI thread. The item
// immediately snapshots the borrowed RGBA pixels before any further calls.
class FormaItem : public QQuickPaintedItem {
public:
  enum Input {
    Move,
    Press,
    Release,
    Cancel,
    Next,
    Previous,
    Activate,
    Commit,
    Step,
    Wheel,
    Blur,
    Escape,
    FocusFirst,
    FocusLast
  };
  struct Frame {
    const unsigned char *pixels;
    bool moving;
  };
  using Render =
      std::function<Frame(int width, int height, float scale, float dt)>;
  using Send = std::function<bool(Input, float x, float y, float amount)>;
  FormaItem(QQuickItem *parent, Render render, Send send);
  ~FormaItem() override;
  // GUI-thread counters for this window's adapter snapshots. Qt's scene
  // graph textures and any renderer-owned caches are separate allocations.
  struct WindowStats {
    quint64 renders = 0, unchanged = 0, bytesCopied = 0, paintRequests = 0;
    quint64 timerTicks = 0, coalescedLayouts = 0, skippedPolishes = 0;
    quint64 snapshots = 0, snapshotBytes = 0, peakSnapshotBytes = 0;
  };
  static WindowStats windowStats(QQuickWindow *);
  // Describe returns scalar offsets and logical pixels. Edit receives scalar
  // offsets too. Only the Qt side deals in UTF-16 code units.
  struct Control {
    unsigned id;
    QAccessible::Role role;
    QRectF bounds;
    QString name;
    bool focused, enabled;
    int minimum = 0, maximum = 0, value = 0;
    QString contents;
    int anchor = 0, caret = 0;
    float caretX = 0;
    QList<float> stops;
    QString description, validation;
    bool selected = false, expanded = false;
    int increment = 1;
    // Ranges and SetValue use integer ticks. The accessible value is in
    // display units, e.g. 1250 ticks at 1000 ticks per second means 1.25 s.
    int ticksPerUnit = 1;
    QString valueText;
    int pageSteps = 10; // Multiples of the arrow step. Zero lets Qt handle it.
  };
  enum Edit { Focus, Trigger, SetValue, Select, Replace, Mark, Jump, Erase };
  using Describe = std::function<QList<Control>()>;
  using Apply = std::function<bool(unsigned, Edit, int, int, const QString &)>;
  void setBridge(QQmlEngine &, Describe, Apply);
  // Called on the GUI thread after rendering. False means the host should
  // keep its native fallback visible. The borrowed pixels are already gone.
  void setFrameStatus(std::function<void(bool)> status);
  // Zero follows the screen's refresh rate. A positive value overrides it.
  void setAnimationInterval(int milliseconds);
  QVariant inputMethodQuery(Qt::InputMethodQuery query) const override;
  // Queue a model change. An immediate redraw consumes this request.
  void polish();
  void redraw();
  bool editingText() const { return hasActiveFocus() && editor() != nullptr; }
  // An editor can reserve Up and Down for navigating between cuts.
  void setVerticalSteps(bool enabled) { verticalSteps = enabled; }
  bool animating() const { return moving; }
  void paint(QPainter *painter) override;

protected:
  void updatePolish() override;
  void mousePressEvent(QMouseEvent *e) override;
  void mouseReleaseEvent(QMouseEvent *e) override;
  void mouseMoveEvent(QMouseEvent *e) override;
  void mouseUngrabEvent() override;
  void hoverMoveEvent(QHoverEvent *e) override;
  void hoverLeaveEvent(QHoverEvent *e) override;
  void wheelEvent(QWheelEvent *e) override;
  void inputMethodEvent(QInputMethodEvent *) override;
  void keyPressEvent(QKeyEvent *e) override;
  void keyReleaseEvent(QKeyEvent *e) override;
  void focusInEvent(QFocusEvent *e) override;
  void focusOutEvent(QFocusEvent *e) override;
  void geometryChange(const QRectF &rect, const QRectF &old) override;
  void itemChange(ItemChange, const ItemChangeData &) override;

private:
  struct WindowState;
  static WindowState *stateFor(QQuickWindow *, bool create);
  void bindWindow(QQuickWindow *);
  bool suspended() const;
  void discardFrame();
  QPointer<WindowState> windowState;
  QMetaObject::Connection windowVisibility;
  void layoutChanged();
  bool input(Input kind, QPointF pos = {}, float amount = 0);
  friend class FormaAccessible;
  void syncControls();
  const Control *editor() const;
  bool edit(unsigned id, Edit op, int a = 0, int b = 0,
            const QString &text = {});
  bool textKey(QKeyEvent *);
  QPointer<QQmlEngine> engine;
  Describe describe;
  Apply apply;
  QList<Control> controls;
  QHash<unsigned, QQuickItem *> proxies;
  Render render;
  Send send;
  std::function<void(bool)> frameStatus;
  QImage frame;
  QElapsedTimer clock;
  QTimer tick;
  int animationInterval = 0;
  bool moving = false;
  bool framePending = false;
  bool paintValid = false;
  bool layoutPending = false;
  bool verticalSteps = true;
};
