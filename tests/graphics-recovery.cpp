#include <QFile>
#include <QGenericPlugin>
#include <QGuiApplication>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <cmath>

class Recovery : public QGenericPlugin
{
  Q_OBJECT
  Q_PLUGIN_METADATA(IID QGenericPluginFactoryInterface_iid FILE "recovery.json")

  QPointer<QQuickWindow> window;
  QPointer<QQuickItem> video;
  QTimer timer;
  int phase = 0;
  int resets = 0;
  int stable = 0;

  void findPlayer(QQuickItem* item)
  {
    if (item->property("displayAspect").isValid() && item->property("paused").isValid()) {
      video = item;
      return;
    }
    for (auto* child : item->childItems()) {
      findPlayer(child);
    }
  }

  void check()
  {
    if (phase == 0) {
      for (auto* win : qGuiApp->topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(win);
        if (!quick || !quick->isExposed()) { continue; }
        findPlayer(quick->contentItem());
        if (!video || !video->property("loaded").toBool()) { continue; }
        window = quick;
        window->setPersistentGraphics(false);
        window->setPersistentSceneGraph(false);
        connect(quick, &QQuickWindow::sceneGraphInvalidated, this, [this] { ++resets; }, Qt::QueuedConnection);
        video->setProperty("paused", true);
        QMetaObject::invokeMethod(video, "seek", Q_ARG(double, 4.0), Q_ARG(bool, true));
        phase = 1;
        break;
      }
      return;
    }
    if (!window || !video) { qApp->exit(1); return; }
    if (phase == 2) {
      if (resets == 0) { return; }
      window->show();
      phase = 3;
      return;
    }
    if (!window->isExposed()) { return; }
    const double position = video->property("position").toDouble();
    if (!video->property("paused").toBool() || std::abs(position - 4.0) > 0.04) {
      stable = 0;
      if (phase == 1) { return; }
      qWarning() << "Lost the paused playhead after rebuilding graphics" << position;
      qApp->exit(1);
      return;
    }
    if (++stable < 15) { return; }
    if (phase == 1) {
      stable = 0;
      phase = 2;
      window->hide();
      window->releaseResources();
      return;
    }
    QFile marker("passed");
    if (!marker.open(QIODevice::WriteOnly)) { qApp->exit(1); return; }
    qApp->quit();
  }

public:
  QObject* create(const QString&, const QString&) override
  {
    if (!qEnvironmentVariableIsSet("ZENITH_TEST_DIR")) { return nullptr; }
    connect(&timer, &QTimer::timeout, this, &Recovery::check);
    timer.start(100);
    return new QObject(this);
  }
};

#include "recovery.moc"
