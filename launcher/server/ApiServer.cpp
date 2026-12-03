// SPDX-License-Identifier: GPL-3.0-only
#include "ApiServer.h"

#include <unistd.h>

#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocalSocket>
#include <QNetworkInterface>
#include <QNetworkProxy>
#include <QTcpServer>
#include <QStandardPaths>

#include "Application.h"
#include "BuildConfig.h"
#include "InstanceList.h"
#include "launch/LogModel.h"
#include "minecraft/MinecraftInstance.h"
#include "server/Playit.h"
#include "server/Upnp.h"
#include "server/ServerAddons.h"
#include "server/ServerBackup.h"
#include "server/ServerCreationTask.h"
#include "server/ServerImport.h"
#include "server/ServerInstallTask.h"
#include "server/ServerJava.h"
#include "server/ServerLookup.h"
#include "server/ServerProcess.h"
#include "server/ServerProperties.h"
#include "server/ServerTypes.h"
#include "tasks/Task.h"

namespace Server {

namespace {

QString stateName(Process::State state)
{
    switch (state) {
        case Process::State::Starting:
            return "starting";
        case Process::State::Running:
            return "running";
        case Process::State::Stopping:
            return "stopping";
        default:
            return "stopped";
    }
}

QString levelName(MessageLevel level)
{
    switch (level.value()) {
        case MessageLevelValue::Error:
        case MessageLevelValue::Fatal:
        case MessageLevelValue::StdErr:
            return "error";
        case MessageLevelValue::Warning:
            return "warn";
        case MessageLevelValue::Debug:
        case MessageLevelValue::Trace:
            return "debug";
        case MessageLevelValue::Launcher:
            return "manager";
        default:
            return "info";
    }
}

QString propertiesPath(MinecraftInstance* instance)
{
    return QDir(instance->gameRoot()).filePath("server.properties");
}

qint64 folderSize(const QString& path)
{
    qint64 total = 0;
    QDirIterator it(path, QDir::Files | QDir::Hidden, QDirIterator::Subdirectories);
    while (it.hasNext()) {
        it.next();
        total += it.fileInfo().size();
    }
    return total;
}

/// What UPnP opened for a server: `{ "port", "externalIp" }`, empty when nothing is open.
QJsonObject upnpState(const QString& root)
{
    QFile file(QDir(root).filePath("upnp.json"));
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    return QJsonDocument::fromJson(file.readAll()).object();
}

void setUpnpState(const QString& root, const QJsonObject& state)
{
    const QString path = QDir(root).filePath("upnp.json");
    if (state.isEmpty()) {
        QFile::remove(path);
        return;
    }
    QFile file(path);
    if (file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        file.write(QJsonDocument(state).toJson());
    }
}

QString notesPath(MinecraftInstance* instance)
{
    return QDir(instance->instanceRoot()).filePath("notes.txt");
}

}  // namespace

ApiServer::ApiServer(QObject* parent) : QObject(parent)
{
    connect(&m_server, &QLocalServer::newConnection, this, &ApiServer::onNewConnection);
    m_upnp = new Upnp(this);
    m_playit = new Playit(this);
    connect(m_playit, &Playit::changed, this, [this] {
        QJsonObject event = m_playit->status();
        event["event"] = "playit.changed";
        broadcast(event);
    });
    m_idleTimer.setInterval(2000);
    connect(&m_idleTimer, &QTimer::timeout, this, [this] {
        bool busy = !m_clients.isEmpty();
        auto list = APPLICATION->instances();
        for (int i = 0; !busy && i < list->count(); ++i) {
            if (auto* instance = list->at(i)) {
                busy = instance->serverProcess()->state() != Process::State::Stopped;
            }
        }
        // three quiet checks in a row, so a UI restarting is not cut off
        m_idleChecks = busy ? 0 : m_idleChecks + 1;
        if (m_idleChecks >= 3) {
            qInfo() << "No UI connected and no server running; quitting.";
            APPLICATION->quit();
        }
    });
}

QString ApiServer::socketPath()
{
    // Same rule as the UI: $TURBOMC_SOCKET, else $XDG_RUNTIME_DIR/turbomc-server.sock, else /tmp/turbomc-server-<uid>.sock
    const QByteArray forced = qgetenv("TURBOMC_SOCKET");
    if (!forced.isEmpty()) {
        return QString::fromLocal8Bit(forced);
    }
    const QByteArray runtime = qgetenv("XDG_RUNTIME_DIR");
    if (!runtime.isEmpty()) {
        return QDir(QString::fromLocal8Bit(runtime)).filePath("turbomc-server.sock");
    }
    return QDir::temp().filePath(QString("turbomc-server-%1.sock").arg(::getuid()));
}

bool ApiServer::listen(QString* error)
{
    QLocalServer::removeServer(socketPath());
    m_server.setSocketOptions(QLocalServer::UserAccessOption);
    if (!m_server.listen(socketPath())) {
        if (error) {
            *error = m_server.errorString();
        }
        return false;
    }
    if (m_exitWhenIdle) {
        m_idleTimer.start();
    }
    watchInstances();
    connect(APPLICATION->instances(), &InstanceList::instancesChanged, this, [this] {
        watchInstances();
        broadcast({ { "event", "servers.changed" } });
    });
    return true;
}

void ApiServer::onNewConnection()
{
    while (auto* socket = m_server.nextPendingConnection()) {
        m_clients.append(socket);
        connect(socket, &QLocalSocket::readyRead, this, [this, socket] { onReadyRead(socket); });
        connect(socket, &QLocalSocket::disconnected, this, [this, socket] {
            m_clients.removeAll(socket);
            m_buffers.remove(socket);
            socket->deleteLater();
        });
    }
}

void ApiServer::onReadyRead(QLocalSocket* socket)
{
    auto& buffer = m_buffers[socket];
    buffer.append(socket->readAll());
    int newline;
    while ((newline = buffer.indexOf('\n')) >= 0) {
        const QByteArray lineData = buffer.left(newline);
        buffer.remove(0, newline + 1);
        if (lineData.trimmed().isEmpty()) {
            continue;
        }
        QJsonParseError parseError;
        const auto doc = QJsonDocument::fromJson(lineData, &parseError);
        if (!doc.isObject()) {
            QJsonObject reply{ { "ok", false }, { "error", "request is not a JSON object" } };
            socket->write(QJsonDocument(reply).toJson(QJsonDocument::Compact) + "\n");
            continue;
        }
        handle(socket, doc.object());
    }
}

void ApiServer::handle(QLocalSocket* socket, const QJsonObject& request)
{
    const QJsonValue id = request.value("id");
    QPointer<QLocalSocket> guard(socket);
    auto send = [guard](QJsonObject reply) {
        if (guard) {
            guard->write(QJsonDocument(reply).toJson(QJsonDocument::Compact) + "\n");
        }
    };
    dispatch(
        request.value("method").toString(), request.value("params").toObject(),
        [id, send](QJsonValue result) { send({ { "id", id }, { "ok", true }, { "result", result } }); },
        [id, send](QString message) { send({ { "id", id }, { "ok", false }, { "error", message } }); });
}

void ApiServer::broadcast(const QJsonObject& event)
{
    const QByteArray data = QJsonDocument(event).toJson(QJsonDocument::Compact) + "\n";
    for (auto* client : m_clients) {
        client->write(data);
    }
}

QJsonObject ApiServer::describe(MinecraftInstance* instance) const
{
    auto* process = instance->serverProcess();
    const auto software = softwareFromKey(instance->settings()->get("ServerSoftware").toString());
    return {
        { "id", instance->id() },
        { "name", instance->name() },
        { "software", softwareKey(software) },
        { "softwareName", softwareName(software) },
        { "version", instance->settings()->get("ServerMcVersion").toString() },
        { "state", stateName(process->state()) },
        { "group", APPLICATION->instances()->getInstanceGroup(instance->id()) },
        { "path", instance->gameRoot() },
        { "eula", Process::eulaAccepted(instance->gameRoot()) },
        { "addons", supportsAddons(software) },
        { "imported", !instance->settings()->get("ImportedFolder").toString().isEmpty() },
    };
}

MinecraftInstance* ApiServer::find(const QJsonObject& params, QString* error) const
{
    const QString id = params.value("id").toString();
    auto* instance = APPLICATION->instances()->getInstanceById(id);
    if (!instance && error) {
        *error = QString("no server with id \"%1\"").arg(id);
    }
    return instance;
}

void ApiServer::watchInstances()
{
    auto list = APPLICATION->instances();
    for (int i = 0; i < list->count(); ++i) {
        auto* instance = list->at(i);
        if (!instance || m_watched.contains(instance->id())) {
            continue;
        }
        m_watched.insert(instance->id());
        const QString id = instance->id();
        auto* process = instance->serverProcess();
        connect(process, &Process::line, this, [this, id](const QString& text, MessageLevel level) {
            broadcast({ { "event", "console.line" }, { "server", id }, { "text", text }, { "level", levelName(level) } });
        });
        connect(process, &Process::stateChanged, this, [this, id](Process::State state) {
            broadcast({ { "event", "server.state" }, { "server", id }, { "state", stateName(state) } });
            updateTunnels();
        });
        connect(process, &Process::exited, this, [this, id](int code, bool crashed) {
            broadcast({ { "event", "server.exited" }, { "server", id }, { "code", code }, { "crashed", crashed } });
        });
    }
}

void ApiServer::updateTunnels()
{
    QList<Playit::Wanted> wanted;
    auto list = APPLICATION->instances();
    for (int i = 0; i < list->count(); ++i) {
        auto* instance = list->at(i);
        if (!instance || instance->serverProcess()->state() == Process::State::Stopped) {
            continue;
        }
        if (!Playit::serverConfig(instance->instanceRoot()).value("enabled").toBool()) {
            continue;
        }
        Properties props;
        props.load(propertiesPath(instance));
        Playit::Wanted w;
        w.root = instance->instanceRoot();
        w.name = instance->name();
        w.port = props.value("server-port").toInt() > 0 ? props.value("server-port").toInt() : 25565;
        wanted.append(w);
    }
    m_playit->setWanted(wanted);
}

void ApiServer::watchTask(Task* task, int number, std::function<void(bool, QString)> done)
{
    connect(task, &Task::progress, this, [this, number, task](qint64 current, qint64 total) {
        broadcast(QJsonObject{ { "event", "task" }, { "task", number }, { "state", "running" },
                               { "progress", total > 0 ? double(current) / double(total) : 0.0 }, { "status", task->getStatus() } });
    });
    connect(task, &Task::status, this, [this, number](const QString& status) {
        broadcast({ { "event", "task" }, { "task", number }, { "state", "running" }, { "status", status } });
    });
    connect(task, &Task::succeeded, this, [this, number, task, done] {
        broadcast({ { "event", "task" }, { "task", number }, { "state", "done" } });
        if (done) {
            done(true, QString());
        }
        task->deleteLater();
    });
    connect(task, &Task::failed, this, [this, number, task, done](const QString& reason) {
        broadcast({ { "event", "task" }, { "task", number }, { "state", "failed" }, { "error", reason } });
        if (done) {
            done(false, reason);
        }
        task->deleteLater();
    });
    connect(task, &Task::aborted, this, [this, number, task, done] {
        broadcast({ { "event", "task" }, { "task", number }, { "state", "failed" }, { "error", "cancelled" } });
        if (done) {
            done(false, "cancelled");
        }
        task->deleteLater();
    });
}

void ApiServer::dispatch(const QString& method, const QJsonObject& params, const std::function<void(QJsonValue)>& ok,
                         const std::function<void(QString)>& fail)
{
    QString error;

    if (method == "hello") {
        ok(QJsonObject{ { "name", "turbomc-server" }, { "protocol", 1 }, { "dataDir", APPLICATION->dataRoot() } });
        return;
    }

    if (method == "software.list") {
        QJsonArray out;
        for (auto software : allSoftware()) {
            out.append(QJsonObject{ { "key", softwareKey(software) }, { "name", softwareName(software) } });
        }
        ok(out);
        return;
    }

    if (method == "software.versions") {
        auto* task = new VersionsTask(softwareFromKey(params.value("software").toString()), params.value("unstable").toBool());
        connect(task, &Task::succeeded, this, [task, ok] {
            QJsonArray out;
            for (const auto& version : task->versions()) {
                out.append(QJsonObject{ { "id", version.id }, { "stable", version.stable }, { "time", version.releaseTime.toString(Qt::ISODate) } });
            }
            ok(out);
            task->deleteLater();
        });
        connect(task, &Task::failed, this, [task, fail](const QString& reason) {
            fail(reason);
            task->deleteLater();
        });
        task->start();
        return;
    }

    if (method == "servers.list") {
        QJsonArray out;
        auto list = APPLICATION->instances();
        for (int i = 0; i < list->count(); ++i) {
            if (auto* instance = list->at(i)) {
                out.append(describe(instance));
            }
        }
        ok(out);
        return;
    }

    if (method == "servers.import.inspect" || method == "servers.import") {
        FolderInfo info = inspectFolder(params.value("path").toString());
        if (info.error.isEmpty()) {
            auto list = APPLICATION->instances();
            for (int i = 0; i < list->count(); ++i) {
                auto* other = list->at(i);
                if (other && QFileInfo(other->settings()->get("ImportedFolder").toString()).canonicalFilePath() == info.path) {
                    info.error = tr("That folder is already in the list (as %1).").arg(other->name());
                }
            }
        }
        if (method == "servers.import.inspect") {
            ok(info.toJson());
            return;
        }
        if (!info.error.isEmpty()) {
            fail(info.error);
            return;
        }
        const QString name = params.value("name").toString().trimmed();
        auto* task = new ImportTask(info);
        task->setName(name.isEmpty() ? info.name : name);
        task->setIcon("default");
        Task* wrapped = APPLICATION->instances()->wrapInstanceTask(task);
        const int number = m_nextTask++;
        watchTask(wrapped, number, nullptr);
        ok(QJsonObject{ { "task", number } });
        wrapped->start();
        return;
    }

    if (method == "servers.create") {
        const QString name = params.value("name").toString().trimmed();
        const QString version = params.value("version").toString();
        if (name.isEmpty() || version.isEmpty()) {
            fail("name and version are required");
            return;
        }
        auto* creation = new CreationTask(softwareFromKey(params.value("software").toString("vanilla")), version);
        creation->setName(name);
        creation->setGroup(params.value("group").toString());
        creation->setIcon("default");
        Task* task = APPLICATION->instances()->wrapInstanceTask(creation);
        const int number = m_nextTask++;
        watchTask(task, number, nullptr);
        ok(QJsonObject{ { "task", number } });
        task->start();
        return;
    }

    if (method == "playit.status") {
        ok(m_playit->status());
        return;
    }
    if (method == "java.list") {
        QJsonArray list;
        for (const auto& j : Java::installed()) {
            list.append(QJsonObject{ { "path", j.path }, { "major", j.major } });
        }
        ok(list);
        return;
    }
    if (method == "java.install") {
        const int major = params.value("major").toInt();
        Java::download(major, [ok, fail](const QString& err) { err.isEmpty() ? ok(QJsonObject{}) : fail(err); });
        return;
    }
    if (method == "playit.install") {
        m_playit->install([ok, fail](const QString& err) { err.isEmpty() ? ok(QJsonObject{}) : fail(err); });
        return;
    }
    if (method == "playit.link") {
        m_playit->startLink([ok, fail](const QString& err, const QString& url) { err.isEmpty() ? ok(QJsonObject{ { "url", url } }) : fail(err); });
        return;
    }
    if (method == "playit.unlink") {
        m_playit->unlink();
        ok(QJsonObject{});
        return;
    }

    // everything below needs an existing server
    auto* instance = find(params, &error);
    if (!instance) {
        fail(error);
        return;
    }
    auto* process = instance->serverProcess();

    if (method == "servers.get") {
        ok(describe(instance));
    } else if (method == "servers.start") {
        QString why;
        if (process->state() != Process::State::Stopped) {
            fail("the server is already running");
        } else if (process->start(&why)) {
            ok(QJsonObject{});
        } else {
            fail(why);  // "eula" means the UI should ask the user and call servers.acceptEula
        }
    } else if (method == "servers.acceptEula") {
        if (Process::acceptEula(instance->gameRoot())) {
            ok(QJsonObject{});
        } else {
            fail("could not write eula.txt");
        }
    } else if (method == "servers.stop") {
        process->stop();
        ok(QJsonObject{});
    } else if (method == "servers.kill") {
        process->kill();
        ok(QJsonObject{});
    } else if (method == "servers.command") {
        process->sendCommand(params.value("text").toString());
        ok(QJsonObject{});
    } else if (method == "servers.console") {
        auto model = process->logModel();
        const int rows = model->rowCount();
        const int first = qMax(0, rows - params.value("max").toInt(1000));
        QJsonArray out;
        for (int i = first; i < rows; ++i) {
            const auto index = model->index(i);
            out.append(QJsonObject{ { "text", model->data(index, Qt::DisplayRole).toString() },
                                    { "level", levelName(MessageLevel(static_cast<MessageLevelValue>(model->data(index, LogModel::LevelRole).toInt()))) } });
        }
        ok(out);
    } else if (method == "servers.rename") {
        instance->setName(params.value("name").toString());
        broadcast({ { "event", "servers.changed" } });
        ok(QJsonObject{});
    } else if (method == "servers.delete") {
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
        } else {
            // An imported server's files are the user's own folder: take only the link away, never what it points to.
            const QString link = QDir(instance->instanceRoot()).filePath("minecraft");
            if (!instance->settings()->get("ImportedFolder").toString().isEmpty() && QFileInfo(link).isSymLink()) {
                QFile::remove(link);
            }
            APPLICATION->instances()->deleteInstance(instance->id());
            ok(QJsonObject{});
        }
    } else if (method == "servers.version.change") {
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
            return;
        }
        if (!instance->settings()->get("ImportedFolder").toString().isEmpty()) {
            fail("this server was imported from your own folder, so its software is managed by you, not by TurboMC Server");
            return;
        }
        const auto software = softwareFromKey(params.value("software").toString());
        const QString version = params.value("version").toString();
        if (version.isEmpty()) {
            fail("pick a version first");
            return;
        }
        const int number = m_nextTask++;
        auto install = [this, instance, software, version, number]() {
            auto* task = new InstallTask(instance, software, version);
            watchTask(task, number, [this](bool ok, QString) {
                if (ok) {
                    broadcast({ { "event", "servers.changed" } });
                }
            });
            task->start();
        };
        // a safety copy of the world first (unless the UI said not to)
        if (params.value("backup").toBool(true) && Backups::hasWorld(instance)) {
            auto backup = Backups::create(instance, QString("before-%1-%2").arg(softwareKey(software), version), &error);
            if (!backup) {
                fail("could not back up the world first: " + error);
                return;
            }
            ok(QJsonObject{ { "task", number } });
            broadcast({ { "event", "task" }, { "task", number }, { "state", "running" }, { "status", "Backing up the world..." } });
            connect(backup.get(), &Task::succeeded, this, [backup, install]() mutable { backup.reset(); install(); });
            connect(backup.get(), &Task::failed, this, [this, backup, number](const QString& reason) mutable {
                broadcast({ { "event", "task" }, { "task", number }, { "state", "failed" }, { "error", "The world could not be backed up first: " + reason } });
                backup.reset();
            });
            backup->start();
        } else {
            ok(QJsonObject{ { "task", number } });
            install();
        }
    } else if (method == "servers.properties.get") {
        Properties props;
        props.load(propertiesPath(instance));
        QJsonArray out;
        for (const auto& entry : props.entries()) {
            out.append(QJsonObject{ { "key", entry.first }, { "value", entry.second }, { "description", Properties::describe(entry.first) } });
        }
        ok(out);
    } else if (method == "servers.properties.set") {
        Properties props;
        props.load(propertiesPath(instance));
        const auto values = params.value("values").toObject();
        for (auto it = values.begin(); it != values.end(); ++it) {
            props.set(it.key(), it.value().toString());
        }
        if (props.save(propertiesPath(instance))) {
            ok(QJsonObject{});
        } else {
            fail("could not save server.properties");
        }
    } else if (method == "servers.addons.list") {
        const auto software = softwareFromKey(instance->settings()->get("ServerSoftware").toString());
        QJsonArray out;
        for (const auto& e : Addons::list(Addons::folderPath(instance, software))) {
            out.append(QJsonObject{ { "file", e.file }, { "title", e.title }, { "version", e.version }, { "project", e.project },
                                    { "size", double(e.size) }, { "enabled", e.enabled } });
        }
        ok(QJsonObject{ { "folder", Addons::folderName(software) }, { "items", out } });
    } else if (method == "servers.addons.remove" || method == "servers.addons.enable") {
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
            return;
        }
        const auto software = softwareFromKey(instance->settings()->get("ServerSoftware").toString());
        const QString folder = Addons::folderPath(instance, software);
        const QString file = params.value("file").toString();
        const bool done = method == "servers.addons.remove" ? Addons::remove(folder, file)
                                                           : Addons::setEnabled(folder, file, params.value("enabled").toBool());
        if (done) {
            ok(QJsonObject{});
        } else {
            fail("that didn't work");
        }
    } else if (method == "servers.addons.search") {
        const auto software = softwareFromKey(instance->settings()->get("ServerSoftware").toString());
        auto* task = new Addons::SearchTask(software, instance->settings()->get("ServerMcVersion").toString(), params.value("query").toString(),
                                            params.value("offset").toInt());
        connect(task, &Task::succeeded, this, [task, ok] {
            ok(QJsonObject{ { "total", task->total() }, { "items", task->results() } });
            task->deleteLater();
        });
        connect(task, &Task::failed, this, [task, fail](const QString& reason) {
            fail(reason);
            task->deleteLater();
        });
        task->start();
    } else if (method == "servers.addons.install") {
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
            return;
        }
        const auto software = softwareFromKey(instance->settings()->get("ServerSoftware").toString());
        auto* task = new Addons::InstallTask(instance, software, instance->settings()->get("ServerMcVersion").toString(),
                                             params.value("project").toString(), params.value("title").toString());
        const int number = m_nextTask++;
        watchTask(task, number, [this](bool, QString) { broadcast({ { "event", "addons.changed" } }); });
        ok(QJsonObject{ { "task", number } });
        task->start();
    } else if (method == "servers.playit.get") {
        const auto config = Playit::serverConfig(instance->instanceRoot());
        ok(QJsonObject{ { "enabled", config.value("enabled").toBool() }, { "address", m_playit->addressFor(instance->instanceRoot()) } });
    } else if (method == "servers.playit.set") {
        auto config = Playit::serverConfig(instance->instanceRoot());
        config["enabled"] = params.value("enabled").toBool();
        Playit::setServerConfig(instance->instanceRoot(), config) ? ok(QJsonObject{}) : fail("could not save");
        updateTunnels();
    } else if (method == "servers.notes.get") {
        QFile file(notesPath(instance));
        ok(QJsonObject{ { "text", file.open(QIODevice::ReadOnly) ? QString::fromUtf8(file.readAll()) : QString() } });
    } else if (method == "servers.notes.set") {
        QFile file(notesPath(instance));
        if (file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            file.write(params.value("text").toString().toUtf8());
            ok(QJsonObject{});
        } else {
            fail("could not save the notes");
        }
    } else if (method == "servers.network.get") {
        Properties props;
        props.load(propertiesPath(instance));
        int port = props.value("server-port", "25565").trimmed().toInt();
        if (port <= 0 || port > 65535) {
            port = 25565;
        }
        QJsonArray addresses;
        for (const auto& iface : QNetworkInterface::allInterfaces()) {
            if (!(iface.flags() & QNetworkInterface::IsUp) || !(iface.flags() & QNetworkInterface::IsRunning) || (iface.flags() & QNetworkInterface::IsLoopBack)) {
                continue;
            }
            for (const auto& entry : iface.addressEntries()) {
                if (entry.ip().protocol() == QAbstractSocket::IPv4Protocol) {
                    addresses.append(QJsonObject{ { "name", iface.humanReadableName() }, { "ip", entry.ip().toString() } });
                }
            }
        }
        const bool running = process->state() != Process::State::Stopped;
        bool free = true;
        if (!running) {
            QTcpServer probe;
            probe.setProxy(QNetworkProxy::NoProxy);  // a web proxy cannot listen
            free = probe.listen(QHostAddress::AnyIPv4, quint16(port));
        }
        const QJsonObject upnp = upnpState(instance->instanceRoot());
        ok(QJsonObject{ { "port", port }, { "addresses", addresses }, { "running", running }, { "portFree", free },
                        { "upnpOpen", upnp.contains("port") }, { "upnpPort", upnp.value("port").toInt() }, { "externalIp", upnp.value("externalIp").toString() } });
    } else if (method == "servers.network.open") {
        Properties props;
        props.load(propertiesPath(instance));
        int port = props.value("server-port", "25565").trimmed().toInt();
        if (port <= 0 || port > 65535) {
            port = 25565;
        }
        const QString root = instance->instanceRoot();
        m_upnp->open(port, QString("TurboMC Server %1").arg(instance->name()), [root, port, ok, fail](const QString& error, const QString& ip) {
            if (!error.isEmpty()) {
                fail(error);
                return;
            }
            setUpnpState(root, QJsonObject{ { "port", port }, { "externalIp", ip } });
            ok(QJsonObject{ { "port", port }, { "externalIp", ip } });
        });
    } else if (method == "servers.network.close") {
        const QString root = instance->instanceRoot();
        const int port = upnpState(root).value("port").toInt();
        if (port <= 0) {
            ok(QJsonObject{});
            return;
        }
        m_upnp->close(port, [root, ok, fail](const QString& error, const QString&) {
            if (!error.isEmpty()) {
                fail(error);
                return;
            }
            setUpnpState(root, QJsonObject{});
            ok(QJsonObject{});
        });
    } else if (method == "servers.disk.get") {
        QList<QPair<QString, qint64>> rows;
        qint64 total = 0;
        const QDir root(instance->gameRoot());
        for (const auto& entry : root.entryInfoList(QDir::AllEntries | QDir::NoDotAndDotDot | QDir::Hidden)) {
            const qint64 size = entry.isDir() ? folderSize(entry.absoluteFilePath()) : entry.size();
            rows.append({ entry.fileName() + (entry.isDir() ? "/" : ""), size });
            total += size;
        }
        const qint64 backups = folderSize(QDir(instance->instanceRoot()).filePath("backups"));
        if (backups > 0) {
            rows.append({ QStringLiteral("backups/ (outside the server folder)"), backups });
            total += backups;
        }
        std::sort(rows.begin(), rows.end(), [](const auto& a, const auto& b) { return a.second > b.second; });
        QJsonArray out;
        for (const auto& row : rows) {
            out.append(QJsonObject{ { "name", row.first }, { "size", double(row.second) } });
        }
        ok(QJsonObject{ { "total", double(total) }, { "entries", out } });
    } else if (method == "servers.worlds.list") {
        Properties props;
        props.load(propertiesPath(instance));
        const QString active = props.value("level-name").trimmed().isEmpty() ? QStringLiteral("world") : props.value("level-name").trimmed();
        QJsonArray out;
        const QDir root(instance->gameRoot());
        for (const auto& name : root.entryList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name | QDir::IgnoreCase)) {
            if (QFileInfo::exists(root.filePath(name + "/level.dat"))) {
                // a world's nether and end folders count towards its size
                qint64 size = folderSize(root.filePath(name));
                for (const auto& extra : { name + "_nether", name + "_the_end" }) {
                    size += folderSize(root.filePath(extra));
                }
                out.append(QJsonObject{ { "name", name }, { "size", double(size) }, { "active", name == active } });
            }
        }
        ok(out);
    } else if (method == "servers.worlds.delete" || method == "servers.worlds.setActive") {
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
            return;
        }
        const QString name = params.value("name").toString();
        const QDir root(instance->gameRoot());
        if (name.isEmpty() || name.contains('/') || name.contains('\\') || name.startsWith('.') || !QFileInfo::exists(root.filePath(name + "/level.dat"))) {
            fail("that isn't a world folder");
            return;
        }
        if (method == "servers.worlds.setActive") {
            Properties props;
            props.load(propertiesPath(instance));
            props.set("level-name", name);
            props.save(propertiesPath(instance)) ? ok(QJsonObject{}) : fail("could not save server.properties");
        } else {
            bool done = QDir(root.filePath(name)).removeRecursively();
            QDir(root.filePath(name + "_nether")).removeRecursively();
            QDir(root.filePath(name + "_the_end")).removeRecursively();
            done ? ok(QJsonObject{}) : fail("could not delete the world");
        }
    } else if (method == "servers.settings.get") {
        auto* st = instance->settings();
        ok(QJsonObject{ { "minMemory", st->get("MinMemAlloc").toInt() },
                        { "maxMemory", st->get("MaxMemAlloc").toInt() },
                        { "jvmArgs", st->get("JvmArgs").toString() },
                        { "javaPath", st->get("OverrideJavaLocation").toBool() ? st->get("JavaPath").toString() : QString() } });
    } else if (method == "servers.settings.set") {
        auto* st = instance->settings();
        const int minMem = params.value("minMemory").toInt();
        const int maxMem = params.value("maxMemory").toInt();
        if (maxMem > 0 && minMem > maxMem) {
            fail("the starting memory can't be more than the maximum");
            return;
        }
        st->set("OverrideMemory", true);
        st->set("MinMemAlloc", minMem);
        st->set("MaxMemAlloc", maxMem);
        st->set("OverrideJavaArgs", true);
        st->set("JvmArgs", params.value("jvmArgs").toString());
        const QString java = params.value("javaPath").toString().trimmed();
        st->set("OverrideJavaLocation", !java.isEmpty());
        st->set("JavaPath", java);
        ok(QJsonObject{});
    } else if (method == "servers.backups.list") {
        QJsonArray out;
        for (const auto& entry : Backups::list(instance)) {
            out.append(QJsonObject{ { "path", entry.path }, { "name", entry.name }, { "time", entry.time.toString(Qt::ISODate) }, { "size", double(entry.size) } });
        }
        ok(out);
    } else if (method == "servers.backups.create") {
        auto task = Backups::create(instance, params.value("label").toString(), &error);
        if (!task) {
            fail(error);
            return;
        }
        // the task is shared; keep it alive until it finishes
        connect(task.get(), &Task::succeeded, this, [task, ok]() mutable { ok(QJsonObject{}); task.reset(); });
        connect(task.get(), &Task::failed, this, [task, fail](const QString& reason) mutable { fail(reason); task.reset(); });
        task->start();
    } else if (method == "servers.backups.restore") {
        const QString path = params.value("path").toString();
        if (process->state() != Process::State::Stopped) {
            fail("stop the server first");
            return;
        }
        if (Backups::hasWorld(instance)) {
            auto safety = Backups::create(instance, "before-restore", &error);
            if (!safety) {
                fail(error);
                return;
            }
            connect(safety.get(), &Task::succeeded, this, [this, safety, instance, path, ok, fail]() mutable {
                safety.reset();
                if (!Backups::removeWorlds(instance)) {
                    fail("could not remove the current world");
                    return;
                }
                auto restore = Backups::restore(instance, path);
                connect(restore.get(), &Task::succeeded, this, [restore, ok]() mutable { ok(QJsonObject{}); restore.reset(); });
                connect(restore.get(), &Task::failed, this, [restore, fail](const QString& r) mutable { fail(r); restore.reset(); });
                restore->start();
            });
            connect(safety.get(), &Task::failed, this, [safety, fail](const QString& r) mutable { fail("could not back up the current world first: " + r); safety.reset(); });
            safety->start();
        } else {
            auto restore = Backups::restore(instance, path);
            connect(restore.get(), &Task::succeeded, this, [restore, ok]() mutable { ok(QJsonObject{}); restore.reset(); });
            connect(restore.get(), &Task::failed, this, [restore, fail](const QString& r) mutable { fail(r); restore.reset(); });
            restore->start();
        }
    } else if (method == "servers.backups.delete") {
        if (QFile::remove(params.value("path").toString())) {
            ok(QJsonObject{});
        } else {
            fail("could not delete the backup");
        }
    } else {
        fail(QString("unknown method \"%1\"").arg(method));
    }
}

}  // namespace Server
