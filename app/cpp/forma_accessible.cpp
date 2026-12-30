#include "forma_item.h"
#include <QtGui/QAccessibleObject>
#include <QtQml/QQmlComponent>
#include <QtQuick/QQuickWindow>
#include <algorithm>
#include <cmath>
#include <optional>

namespace {
int units(const QString &s, int scalars) {
  int pos = 0;
  while (pos < s.size() && scalars-- > 0) {
    if (s.at(pos++).isHighSurrogate() && pos < s.size() &&
        s.at(pos).isLowSurrogate())
      ++pos;
  }
  return pos;
}
} // namespace

// Empty Quick items give each control a place in the real window's accessible
// hierarchy. They never paint, take input, or own the application model.
class FormaAccessible final : public QAccessibleObject,
                              public QAccessibleActionInterface,
                              public QAccessibleValueInterface,
                              public QAccessibleTextInterface,
                              public QAccessibleEditableTextInterface {
  FormaItem *host;
  using Control = FormaItem::Control;
  Control c;
  QVariant displayUnits(int ticks) const {
    if (c.ticksPerUnit <= 1)
      return ticks;
    return double(ticks) / c.ticksPerUnit;
  }
  void setTicks(double ticks) {
    if (state().disabled || state().invisible || c.minimum > c.maximum)
      return;
    const auto bounded =
        std::clamp(ticks, double(c.minimum), double(c.maximum));
    host->edit(c.id, FormaItem::SetValue, int(std::round(bounded)));
  }
  QRect global(QRectF r) const {
    return QRectF(host->mapToGlobal(r.topLeft()),
                  host->mapToGlobal(r.bottomRight()))
        .normalized()
        .toAlignedRect();
  }

public:
  FormaAccessible(QQuickItem *proxy, FormaItem *host, const Control &c)
      : QAccessibleObject(proxy), host(host), c(c) {}
  void refresh(const Control &next) {
    auto old = c;
    c = next;
    if (!QAccessible::isActive())
      return;
    auto event = [this](QAccessible::Event type) {
      QAccessibleEvent e(this, type);
      QAccessible::updateAccessibility(&e);
    };
    if (old.name != c.name)
      event(QAccessible::NameChanged);
    if (old.description != c.description || old.validation != c.validation)
      event(QAccessible::DescriptionChanged);
    if (old.bounds != c.bounds)
      event(QAccessible::LocationChanged);
    if (!old.focused && c.focused)
      event(QAccessible::Focus);
    QAccessible::State changes;
    changes.disabled = old.enabled != c.enabled;
    changes.focused = old.focused != c.focused;
    changes.selected = (role() == QAccessible::ListItem ||
                        role() == QAccessible::RadioButton) &&
                       old.selected != c.selected;
    changes.checked =
        (role() == QAccessible::CheckBox && bool(old.value) != bool(c.value)) ||
        (role() == QAccessible::RadioButton && changes.selected);
    changes.expanded = changes.collapsed =
        role() == QAccessible::ComboBox && old.expanded != c.expanded;
    if (changes.disabled || changes.checked || changes.focused ||
        changes.selected || changes.expanded) {
      QAccessibleStateChangeEvent e(this, changes);
      QAccessible::updateAccessibility(&e);
    }
    if (role() == QAccessible::ComboBox && old.contents != c.contents) {
      QAccessibleValueChangeEvent e(this, c.contents);
      QAccessible::updateAccessibility(&e);
    }
    if (role() == QAccessible::Slider &&
        (old.value != c.value || old.ticksPerUnit != c.ticksPerUnit ||
         old.valueText != c.valueText)) {
      QAccessibleValueChangeEvent e(this, currentValue());
      QAccessible::updateAccessibility(&e);
    }
    if (role() == QAccessible::EditableText) {
      if (old.contents != c.contents) {
        QAccessibleTextUpdateEvent e(this, 0, old.contents, c.contents);
        e.setCursorPosition(c.caret);
        QAccessible::updateAccessibility(&e);
      }
      if (old.anchor != c.anchor || old.caret != c.caret) {
        QAccessibleTextSelectionEvent e(this, std::min(c.anchor, c.caret),
                                        std::max(c.anchor, c.caret));
        e.setCursorPosition(c.caret);
        QAccessible::updateAccessibility(&e);
      }
    }
  }
  QWindow *window() const override { return host->window(); }
  QAccessibleInterface *parent() const override {
    if (!window())
      return nullptr;
    for (auto *p = host->parentItem(); p && p != host->window()->contentItem();
         p = p->parentItem()) {
      if (auto *a = QAccessible::queryAccessibleInterface(p))
        return a;
    }
    return QAccessible::queryAccessibleInterface(window());
  }
  int childCount() const override { return 0; }
  QAccessibleInterface *child(int) const override { return nullptr; }
  int indexOfChild(const QAccessibleInterface *) const override { return -1; }
  QAccessible::Role role() const override { return c.role; }
  QRect rect() const override { return global(c.bounds); }
  QString text(QAccessible::Text t) const override {
    if (t == QAccessible::Name)
      return c.name;
    if (t == QAccessible::Description)
      return c.validation.isEmpty() ? c.description : c.validation;
    if (t == QAccessible::Value) {
      if (role() == QAccessible::Slider)
        return c.valueText.isEmpty() ? currentValue().toString() : c.valueText;
      return c.contents;
    }
    return {};
  }
  void setText(QAccessible::Text t, const QString &s) override {
    if (t == QAccessible::Value && role() == QAccessible::EditableText)
      replaceText(0, characterCount(), s);
  }
  QAccessible::State state() const override {
    QAccessible::State s;
    s.focusable = true;
    s.disabled = !c.enabled || !host->isEnabled();
    s.invisible = !host->isVisible();
    s.focused =
        c.focused && !s.disabled && !s.invisible && host->hasActiveFocus();
    s.checkable = role() == QAccessible::CheckBox;
    s.checked = s.checkable && c.value;
    s.selectable =
        role() == QAccessible::ListItem || role() == QAccessible::RadioButton;
    s.selected = s.selectable && c.selected;
    if (role() == QAccessible::RadioButton) {
      s.checkable = true;
      s.checked = c.selected;
    }
    s.hasPopup = s.expandable = role() == QAccessible::ComboBox;
    s.expanded = s.expandable && c.expanded;
    s.collapsed = s.expandable && !c.expanded;
    s.editable = s.selectableText = role() == QAccessible::EditableText;
    return s;
  }
  void *interface_cast(QAccessible::InterfaceType t) override {
    if (t == QAccessible::ActionInterface)
      return static_cast<QAccessibleActionInterface *>(this);
    if (t == QAccessible::ValueInterface && role() == QAccessible::Slider)
      return static_cast<QAccessibleValueInterface *>(this);
    if (role() == QAccessible::EditableText) {
      if (t == QAccessible::TextInterface)
        return static_cast<QAccessibleTextInterface *>(this);
      if (t == QAccessible::EditableTextInterface)
        return static_cast<QAccessibleEditableTextInterface *>(this);
    }
    return nullptr;
  }
  QStringList actionNames() const override {
    QStringList actions{setFocusAction()};
    if (role() == QAccessible::Slider)
      actions << increaseAction() << decreaseAction();
    if (role() == QAccessible::CheckBox)
      actions << toggleAction();
    if (role() == QAccessible::ComboBox)
      actions << showMenuAction();
    if (role() == QAccessible::Button || role() == QAccessible::MenuItem ||
        role() == QAccessible::ListItem || role() == QAccessible::RadioButton)
      actions << pressAction();
    return actions;
  }
  void doAction(const QString &a) override {
    if (state().disabled || state().invisible || !actionNames().contains(a))
      return;
    if (a == setFocusAction()) {
      host->forceActiveFocus();
      host->edit(c.id, FormaItem::Focus);
    } else if (a == increaseAction() || a == decreaseAction())
      setTicks(double(c.value) +
               (a == increaseAction() ? 1. : -1.) * std::max(1, c.increment));
    else
      host->edit(c.id, FormaItem::Trigger);
  }
  QStringList keyBindingsForAction(const QString &) const override {
    return {};
  }
  QVariant minimumValue() const override { return displayUnits(c.minimum); }
  QVariant maximumValue() const override { return displayUnits(c.maximum); }
  QVariant currentValue() const override { return displayUnits(c.value); }
  QVariant minimumStepSize() const override {
    return displayUnits(std::max(1, c.increment));
  }
  void setCurrentValue(const QVariant &v) override {
    bool ok = false;
    const double n = v.toDouble(&ok);
    if (ok && std::isfinite(n))
      setTicks(n * std::max(1, c.ticksPerUnit));
  }
  int cursorPosition() const override { return c.caret; }
  void setCursorPosition(int i) override { setSelection(0, i, i); }
  int selectionCount() const override { return c.anchor != c.caret; }
  void selection(int i, int *a, int *b) const override {
    *a = *b = -1;
    if (i == 0 && selectionCount()) {
      *a = std::min(c.anchor, c.caret);
      *b = std::max(c.anchor, c.caret);
    }
  }
  void addSelection(int a, int b) override { setSelection(0, a, b); }
  void removeSelection(int i) override { setSelection(i, c.caret, c.caret); }
  void setSelection(int i, int a, int b) override {
    if (i == 0 && !state().disabled && !state().invisible)
      host->edit(c.id, FormaItem::Select, a, b);
  }
  QString text(int a, int b) const override {
    return c.contents.mid(a, b < 0 ? -1 : b - a);
  }
  int characterCount() const override { return c.contents.size(); }
  QRect characterRect(int i) const override {
    if (i < 0 || i > characterCount())
      return {};
    const int n = c.contents.left(i).toUcs4().size();
    if (n >= c.stops.size())
      return {};
    float x = c.stops[n], y = c.stops.value(n + 1, x);
    return global({c.bounds.x() + std::min(x, y), c.bounds.center().y() - 10,
                   std::max(1.f, std::abs(y - x)), 20});
  }
  int offsetAtPoint(const QPoint &pt) const override {
    if (!rect().contains(pt) || c.stops.isEmpty())
      return -1;
    auto x = host->mapFromGlobal(pt).x() - c.bounds.x();
    auto it = std::min_element(
        c.stops.cbegin(), c.stops.cend(),
        [x](float a, float b) { return std::abs(a - x) < std::abs(b - x); });
    return units(c.contents, it - c.stops.cbegin());
  }
  void scrollToSubstring(int, int) override {}
  QString attributes(int, int *a, int *b) const override {
    *a = 0;
    *b = characterCount();
    return {};
  }
  void deleteText(int a, int b) override { replaceText(a, b, {}); }
  void insertText(int i, const QString &s) override { replaceText(i, i, s); }
  void replaceText(int a, int b, const QString &s) override {
    if (!state().disabled && !state().invisible)
      host->edit(c.id, FormaItem::Replace, a, b, s);
  }
};

void FormaItem::setBridge(QQmlEngine &e, Describe d, Apply a) {
  engine = &e;
  describe = std::move(d);
  apply = std::move(a);
  redraw();
}
void FormaItem::syncControls() {
  if (!describe)
    return;
  const auto last = editor() ? std::optional<Control>(*editor()) : std::nullopt;
  controls = frame.isNull() ? QList<Control>{} : describe();
  auto stale = proxies.keys();
  for (auto &c : controls) {
    c.anchor = units(c.contents, c.anchor);
    c.caret = units(c.contents, c.caret);
    if (!engine)
      continue;
    stale.removeOne(c.id);
    auto *proxy = proxies.value(c.id);
    if (!proxy) {
      QQmlComponent component(engine);
      component.setData(
          "import QtQuick\nItem { Accessible.role: Accessible.Grouping }",
          QUrl());
      proxy = qobject_cast<QQuickItem *>(
          component.beginCreate(engine->rootContext()));
      if (!proxy) {
        qWarning() << component.errors();
        continue;
      }
      proxy->setParent(this);
      proxy->setParentItem(this);
      QAccessible::registerAccessibleInterface(
          new FormaAccessible(proxy, this, c));
      proxies.insert(c.id, proxy);
      component.completeCreate();
    }
    proxy->setPosition(c.bounds.topLeft());
    proxy->setSize(c.bounds.size());
    auto *iface = dynamic_cast<FormaAccessible *>(
        QAccessible::queryAccessibleInterface(proxy));
    if (iface)
      iface->refresh(c);
  }
  for (auto id : stale)
    delete proxies.take(id);
  const auto *current = editor();
  if (last.has_value() != bool(current))
    setFlag(ItemAcceptsInputMethod, current != nullptr);
  // Avoid waking the system input method on unrelated animation frames.
  if (last && current && last->id == current->id &&
      last->caret == current->caret && last->anchor == current->anchor &&
      last->contents == current->contents && last->caretX == current->caretX &&
      last->bounds == current->bounds)
    return;
  if (last || current)
    updateInputMethod(Qt::ImQueryAll);
}
