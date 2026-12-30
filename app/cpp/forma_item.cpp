#include "forma_item.h"
#include <QtGui/QClipboard>
#include <QtGui/QGuiApplication>
#include <QtGui/QInputMethod>
#include <QtGui/QKeyEvent>
#include <QtGui/QPainter>
#include <QtGui/QScreen>
#include <QtQuick/QQuickWindow>
#include <algorithm>
#include <cstring>
#include <utility>

// One observer per Quick window, owned by the window. Look it up on attach,
// never in paint() or on the render thread.
struct FormaItem::WindowState : QObject {
  using QObject::QObject;
  WindowStats counts;
};
FormaItem::WindowState *FormaItem::stateFor(QQuickWindow *view, bool create) {
  if (!view)
    return nullptr;
  for (auto *child : view->children())
    if (auto *state = dynamic_cast<WindowState *>(child))
      return state;
  return create ? new WindowState(view) : nullptr;
}
FormaItem::WindowStats FormaItem::windowStats(QQuickWindow *view) {
  auto *state = stateFor(view, false);
  return state ? state->counts : WindowStats{};
}
void FormaItem::bindWindow(QQuickWindow *view) {
  disconnect(windowVisibility);
  discardFrame();
  clock.invalidate();
  windowState = stateFor(view, true);
  if (view)
    windowVisibility = connect(view, &QWindow::visibilityChanged, this,
                               [this] { layoutChanged(); });
}
bool FormaItem::suspended() const {
  return !windowState || !isVisible() || !window() || !window()->isVisible() ||
         window()->visibility() == QWindow::Minimized;
}
void FormaItem::discardFrame() {
  if (frame.isNull())
    return;
  if (windowState) {
    --windowState->counts.snapshots;
    windowState->counts.snapshotBytes -= frame.sizeInBytes();
  }
  frame = {};
}
FormaItem::FormaItem(QQuickItem *parent, Render render, Send send)
    : QQuickPaintedItem(parent), render(std::move(render)),
      send(std::move(send)) {
  setAcceptedMouseButtons(Qt::LeftButton);
  setAcceptHoverEvents(true);
  setActiveFocusOnTab(true);
  tick.setTimerType(Qt::PreciseTimer);
  tick.setSingleShot(true);
  bindWindow(window());
  connect(&tick, &QTimer::timeout, this, [this] {
    if (windowState)
      ++windowState->counts.timerTicks;
    polish();
  });
}
FormaItem::~FormaItem() { discardFrame(); }
void FormaItem::setFrameStatus(std::function<void(bool)> status) {
  frameStatus = std::move(status);
}
void FormaItem::setAnimationInterval(int milliseconds) {
  animationInterval = std::max(0, milliseconds);
}
void FormaItem::polish() {
  if (!suspended()) {
    framePending = true;
    QQuickItem::polish();
  }
}
void FormaItem::updatePolish() {
  QQuickPaintedItem::updatePolish();
  // The Qt queue can still contain a resize or timer request already served
  // by a synchronous press and release. Don't render that pose a third time.
  if (framePending)
    redraw();
  else if (windowState)
    ++windowState->counts.skippedPolishes;
}
void FormaItem::redraw() {
  tick.stop();
  moving = false;
  framePending = false;
  layoutPending = false;
  const auto scale = window() ? window()->effectiveDevicePixelRatio() : 1.;
  const int w = qRound(width() * scale), h = qRound(height() * scale);
  if (suspended() && w > 0 && h > 0) {
    discardFrame();
    clock.invalidate();
    return;
  }
  Frame result{};
  if (w > 0 && h > 0) {
    const float dt =
        clock.isValid() ? std::min(0.10f, clock.nsecsElapsed() * 1.e-9f) : 0.f;
    clock.start();
    ++windowState->counts.renders;
    result = render(w, h, scale, dt);
  }
  // Keep the owned snapshot across ticks. An unchanged pose still needs its
  // semantic updates and next tick, but no image copy or texture update.
  const bool resized = frame.size() != QSize(w, h);
  if (!result.pixels || resized)
    discardFrame();
  if (result.pixels && resized) {
    frame = QImage(w, h, QImage::Format_RGBA8888_Premultiplied);
    if (!frame.isNull()) {
      auto &counts = windowState->counts;
      ++counts.snapshots;
      counts.snapshotBytes += frame.sizeInBytes();
      counts.peakSnapshotBytes =
          std::max(counts.peakSnapshotBytes, counts.snapshotBytes);
    }
  }
  if (frame.isNull()) {
    clock.invalidate();
    // Suspending releases the CPU snapshot while Qt can retain a texture.
    // An invalid first result on reveal must clear that last painted pose.
    if (paintValid) {
      paintValid = false;
      if (windowState)
        ++windowState->counts.paintRequests;
      update();
    }
  } else {
    const auto bytes = frame.sizeInBytes();
    if (resized || std::memcmp(frame.constBits(), result.pixels, bytes) != 0) {
      std::memcpy(frame.bits(), result.pixels, bytes);
      paintValid = true;
      windowState->counts.bytesCopied += bytes;
      ++windowState->counts.paintRequests;
      update();
    } else {
      ++windowState->counts.unchanged;
    }
    if (result.moving) {
      moving = true;
      const auto *screen = window()->screen();
      const double hz = screen ? screen->refreshRate() : 60.;
      const int interval = std::clamp(int(1000. / std::max(1., hz)), 8, 16);
      tick.start(animationInterval ? animationInterval : interval);
    }
  }
  syncControls();
  if (frameStatus)
    frameStatus(!frame.isNull());
}
void FormaItem::paint(QPainter *p) { p->drawImage(boundingRect(), frame); }
void FormaItem::layoutChanged() {
  // Accessibility and IME clients can query a changed layout immediately.
  // Other panels share a single pass before Qt syncs the scene.
  if (describe || suspended() || width() <= 0 || height() <= 0) {
    redraw();
    return;
  }
  if (layoutPending)
    ++windowState->counts.coalescedLayouts;
  layoutPending = true;
  polish();
}
void FormaItem::geometryChange(const QRectF &r, const QRectF &old) {
  QQuickPaintedItem::geometryChange(r, old);
  if (r.size() != old.size())
    layoutChanged();
}
void FormaItem::itemChange(ItemChange change, const ItemChangeData &data) {
  QQuickPaintedItem::itemChange(change, data);
  if (change == ItemSceneChange)
    bindWindow(data.window);
  // A hidden Quick item can retain focus. Drop preedit, held keys and
  // pointer capture even when Qt doesn't transfer focus to a sibling.
  if ((change == ItemVisibleHasChanged || change == ItemEnabledHasChanged) &&
      !data.boolValue && hasActiveFocus()) {
    if (flags().testFlag(ItemAcceptsInputMethod))
      QGuiApplication::inputMethod()->reset();
    input(Blur);
  }
  if (change == ItemDevicePixelRatioHasChanged || change == ItemSceneChange ||
      change == ItemVisibleHasChanged)
    layoutChanged();
}
bool FormaItem::input(Input kind, QPointF pos, float delta) {
  // A click can arrive between resize and polish. Refresh the hit map first.
  if (layoutPending)
    redraw();
  const bool handled = send(kind, pos.x(), pos.y(), delta);
  if (handled)
    redraw();
  return handled;
}
void FormaItem::mousePressEvent(QMouseEvent *e) {
  forceActiveFocus(Qt::MouseFocusReason);
  e->setAccepted(input(Press, e->position()));
}
void FormaItem::mouseMoveEvent(QMouseEvent *e) {
  e->setAccepted(input(Move, e->position()));
}
void FormaItem::mouseReleaseEvent(QMouseEvent *e) {
  e->setAccepted(input(Release, e->position()));
}
void FormaItem::mouseUngrabEvent() { input(Cancel); }
void FormaItem::hoverMoveEvent(QHoverEvent *e) { input(Move, e->position()); }
void FormaItem::hoverLeaveEvent(QHoverEvent *) { input(Move, {-1, -1}); }
void FormaItem::wheelEvent(QWheelEvent *e) {
  if (e->modifiers() & (Qt::ControlModifier | Qt::MetaModifier)) {
    e->ignore();
    return;
  }
  const float steps = e->pixelDelta().y() ? e->pixelDelta().y() / 48.f
                                          : e->angleDelta().y() / 120.f;
  e->setAccepted(steps != 0 && input(Wheel, e->position(), steps));
}
void FormaItem::focusInEvent(QFocusEvent *e) {
  if (e->reason() == Qt::TabFocusReason)
    input(FocusFirst);
  if (e->reason() == Qt::BacktabFocusReason)
    input(FocusLast);
  QQuickPaintedItem::focusInEvent(e);
}
void FormaItem::focusOutEvent(QFocusEvent *e) {
  if (editor())
    QGuiApplication::inputMethod()->reset();
  input(Blur);
  QQuickPaintedItem::focusOutEvent(e);
}
void FormaItem::keyPressEvent(QKeyEvent *e) {
  if (editor() && textKey(e)) {
    e->accept();
    return;
  }
  if (e->modifiers() &
      (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier)) {
    e->ignore();
    return;
  }
  if (!verticalSteps && (e->key() == Qt::Key_Up || e->key() == Qt::Key_Down)) {
    e->ignore();
    return;
  }
  switch (e->key()) {
  case Qt::Key_Tab:
  case Qt::Key_Backtab:
    if (!input(e->key() == Qt::Key_Backtab || e->modifiers() & Qt::ShiftModifier
                   ? Previous
                   : Next))
      QQuickPaintedItem::keyPressEvent(e);
    break;
  case Qt::Key_Escape:
    e->setAccepted(input(Escape));
    break;
  case Qt::Key_Return:
  case Qt::Key_Enter:
  case Qt::Key_Space:
    e->setAccepted(e->isAutoRepeat() || input(Activate));
    break;
  case Qt::Key_Left:
  case Qt::Key_Down:
    e->setAccepted(input(Step, {}, -1));
    break;
  case Qt::Key_Right:
  case Qt::Key_Up:
    e->setAccepted(input(Step, {}, 1));
    break;
  case Qt::Key_Home:
  case Qt::Key_End:
    // Controls::step reserves these directions for the two endpoints.
    e->setAccepted(input(Step, {}, e->key() == Qt::Key_Home ? -100000 : 100000));
    break;
  case Qt::Key_PageUp:
  case Qt::Key_PageDown: {
    const auto it =
        std::find_if(controls.cbegin(), controls.cend(), [](const Control &c) {
          return c.focused && c.enabled && c.role == QAccessible::Slider;
        });
    // Keep unclaimed page keys available to scrollable parents. The two
    // endpoint values are reserved for Home and End in the Step protocol.
    if (it == controls.cend() || it->pageSteps <= 0 ||
        it->pageSteps >= 100000) {
      e->ignore();
      return;
    }
    const int page = it->pageSteps;
    e->setAccepted(input(Step, {}, e->key() == Qt::Key_PageUp ? page : -page));
    break;
  }
  default:
    QQuickPaintedItem::keyPressEvent(e);
  }
}
void FormaItem::keyReleaseEvent(QKeyEvent *e) {
  if (editor()) {
    QQuickPaintedItem::keyReleaseEvent(e);
    return;
  }
  switch (e->key()) {
  case Qt::Key_Return:
  case Qt::Key_Enter:
  case Qt::Key_Space:
    e->setAccepted(e->isAutoRepeat() || input(Commit));
    break;
  default:
    QQuickPaintedItem::keyReleaseEvent(e);
  }
}

const FormaItem::Control *FormaItem::editor() const {
  if (!isEnabled() || !isVisible())
    return nullptr;
  for (const auto &c : controls)
    if (c.focused && c.enabled && c.role == QAccessible::EditableText)
      return &c;
  return nullptr;
}

bool FormaItem::edit(unsigned id, Edit op, int a, int b, const QString &text) {
  if (!apply || !isEnabled() || !isVisible())
    return false;
  if (op == Select || op == Replace || op == Mark) {
    auto it = std::find_if(controls.cbegin(), controls.cend(),
                           [id](const Control &c) { return c.id == id; });
    if (it == controls.cend())
      return false;
    const auto &s = op == Mark ? text : it->contents;
    auto scalar = [&](int pos) {
      return s.left(std::max(0, pos)).toUcs4().size();
    };
    a = scalar(a);
    b = scalar(b);
  }
  if (!apply(id, op, a, b, text))
    return false;
  redraw();
  return true;
}

QVariant FormaItem::inputMethodQuery(Qt::InputMethodQuery q) const {
  const auto *c = editor();
  if (q == Qt::ImEnabled)
    return bool(c);
  if (!c)
    return QQuickPaintedItem::inputMethodQuery(q);
  switch (q) {
  case Qt::ImCursorRectangle:
    return QRectF(c->bounds.x() + c->caretX, c->bounds.center().y() - 10, 1,
                  20);
  case Qt::ImSurroundingText:
    return c->contents;
  case Qt::ImAnchorPosition:
    return c->anchor;
  case Qt::ImAbsolutePosition:
  case Qt::ImCursorPosition:
    return c->caret;
  case Qt::ImCurrentSelection:
    return c->contents.mid(std::min(c->anchor, c->caret),
                           std::abs(c->anchor - c->caret));
  case Qt::ImTextBeforeCursor:
    return c->contents.left(c->caret);
  case Qt::ImTextAfterCursor:
    return c->contents.mid(c->caret);
  case Qt::ImHints:
    return int(Qt::ImhNone);
  default:
    return QQuickPaintedItem::inputMethodQuery(q);
  }
}

void FormaItem::inputMethodEvent(QInputMethodEvent *e) {
  const auto *c = editor();
  if (!c) {
    e->ignore();
    return;
  }
  const unsigned id = c->id;
  const auto marked = e->preeditString();
  int cursor = marked.size();
  if (!e->commitString().isEmpty() || e->replacementLength()) {
    int start = std::min(c->anchor, c->caret);
    int end = std::max(c->anchor, c->caret);
    if (e->replacementLength() || e->replacementStart()) {
      start += e->replacementStart();
      end = start + e->replacementLength();
    }
    edit(id, Replace, start, end, e->commitString());
  }
  for (const auto &attr : e->attributes()) {
    if (attr.type == QInputMethodEvent::Cursor)
      cursor = attr.start;
    if (attr.type == QInputMethodEvent::Selection)
      edit(id, Select, attr.start, attr.start + attr.length);
  }
  edit(id, Mark, cursor, cursor, marked);
  e->accept();
}

bool FormaItem::textKey(QKeyEvent *e) {
  const auto c = *editor();
  const int a = std::min(c.anchor, c.caret), b = std::max(c.anchor, c.caret);
  if (e->matches(QKeySequence::SelectAll))
    return edit(c.id, Select, 0, c.contents.size());
  if (e->matches(QKeySequence::Copy) || e->matches(QKeySequence::Cut)) {
    if (a != b) {
      QGuiApplication::clipboard()->setText(c.contents.mid(a, b - a));
      if (e->matches(QKeySequence::Cut))
        return edit(c.id, Replace, a, b);
    }
    return true;
  }
  if (e->matches(QKeySequence::Paste))
    return edit(c.id, Replace, a, b, QGuiApplication::clipboard()->text());
  // Some platforms deliver AltGr as Ctrl+Alt alongside composed text.
  if (e->modifiers().testFlag(Qt::MetaModifier) ||
      (e->modifiers().testFlag(Qt::ControlModifier) &&
       !e->modifiers().testFlag(Qt::AltModifier)))
    return false;
  const bool extend = e->modifiers().testFlag(Qt::ShiftModifier);
  switch (e->key()) {
  case Qt::Key_Home:
  case Qt::Key_End:
  case Qt::Key_Left:
  case Qt::Key_Right:
    return edit(c.id, Jump,
                e->key() == Qt::Key_Home   ? -INT_MAX
                : e->key() == Qt::Key_End  ? INT_MAX
                : e->key() == Qt::Key_Left ? -1
                                           : 1,
                extend);
  case Qt::Key_Backspace:
  case Qt::Key_Delete:
    return edit(c.id, Erase, e->key() == Qt::Key_Backspace);
  case Qt::Key_Return:
  case Qt::Key_Enter:
    return true;
  default:
    return !e->text().isEmpty() && e->text().front().unicode() >= 32 &&
           edit(c.id, Replace, a, b, e->text());
  }
}
