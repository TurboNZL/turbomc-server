// SPDX-License-Identifier: GPL-3.0-only
#include "Playit.h"

#include <QDir>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QRandomGenerator>
#include <QSysInfo>

#include "Application.h"

namespace Server {

namespace {
const char* const API = "https://api.playit.gg";
const char* const RELEASES = "https://github.com/playit-cloud/playit-agent/releases/latest/download/";

QString assetName()
{
    return QSysInfo::currentCpuArchitecture().contains("arm") || QSysInfo::currentCpuArchitecture().contains("aarch64") ? "playit-linux-aarch64"
                                                                                                                         : "playit-linux-amd64";
}
}  // namespace

Playit::Playit(QObject* parent) : QObject(parent)
{
    m_poll.setInterval(3000);
    connect(&m_poll, &QTimer::timeout, this, &Playit::pollLink);
    connect(&m_agent, &QProcess::finished, this, [this] {
        if (m_state == "running" || m_state == "starting") {
            setState(m_wanted.isEmpty() ? "off" : "error", m_wanted.isEmpty() ? QString() : tr("The playit program stopped."));
        }
    });
    if (linked()) {
        m_state = "off";
    }
}

Playit::~Playit()
{
    stopAgent();
}

QString Playit::folder() const
{
    return QDir(APPLICATION->dataRoot()).filePath("playit");
}

bool Playit::installed() const
{
    return QFileInfo(QDir(folder()).filePath("playit")).isExecutable();
}

QString Playit::secret() const
{
    QFile file(QDir(folder()).filePath("secret.txt"));
    return file.open(QIODevice::ReadOnly) ? QString::fromUtf8(file.readAll()).trimmed() : QString();
}

bool Playit::linked() const
{
    return !secret().isEmpty();
}

QJsonObject Playit::status() const
{
    return { { "installed", installed() }, { "linked", linked() }, { "state", m_state }, { "message", m_message }, { "claimUrl", m_claimUrl } };
}

void Playit::setState(const QString& state, const QString& message)
{
    m_state = state;
    m_message = message;
    emit changed();
}

QJsonObject Playit::serverConfig(const QString& root)
{
    QFile file(QDir(root).filePath("playit.json"));
    return file.open(QIODevice::ReadOnly) ? QJsonDocument::fromJson(file.readAll()).object() : QJsonObject{};
}

bool Playit::setServerConfig(const QString& root, const QJsonObject& config)
{
    QFile file(QDir(root).filePath("playit.json"));
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        return false;
    }
    file.write(QJsonDocument(config).toJson());
    return true;
}

QString Playit::addressFor(const QString& root) const
{
    return m_addresses.value(root);
}

// ------------------------------------------------------------- web API

void Playit::post(const QString& path, const QJsonObject& body, const QString& key, JsonDone done)
{
    QNetworkRequest request{ QUrl(QString(API) + path) };
    request.setHeader(QNetworkRequest::ContentTypeHeader, "application/json");
    if (!key.isEmpty()) {
        request.setRawHeader("Authorization", ("Agent-Key " + key).toUtf8());
    }
    auto* reply = APPLICATION->network()->post(request, QJsonDocument(body).toJson(QJsonDocument::Compact));
    connect(reply, &QNetworkReply::finished, this, [reply, done = std::move(done)] {
        const QByteArray raw = reply->readAll();
        const auto doc = QJsonDocument::fromJson(raw);
        if (reply->error() != QNetworkReply::NoError && doc.isNull()) {
            done(reply->errorString(), {});
        } else if (doc.object().value("status").toString() == "success") {
            done({}, doc.object().value("data"));
        } else {
            const auto data = doc.object().value("data");
            done(data.isString() ? data.toString() : data.toObject().value("type").toString(QString::fromUtf8(raw.left(200))), data);
        }
        reply->deleteLater();
    });
}

// ------------------------------------------------------------- install

void Playit::install(Done done)
{
    if (!QDir().mkpath(folder())) {
        done(tr("Could not create %1").arg(folder()));
        return;
    }
    QNetworkRequest request{ QUrl(QString(RELEASES) + assetName()) };
    request.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
    auto* reply = APPLICATION->network()->get(request);
    connect(reply, &QNetworkReply::finished, this, [this, reply, done = std::move(done)] {
        if (reply->error() != QNetworkReply::NoError) {
            done(tr("Could not download playit: %1").arg(reply->errorString()));
        } else {
            const QByteArray data = reply->readAll();
            const QString target = QDir(folder()).filePath("playit");
            QFile::remove(target);
            QFile file(target);
            if (data.size() < 1000000 || !file.open(QIODevice::WriteOnly)) {
                done(tr("The playit download looked wrong."));
            } else {
                file.write(data);
                file.close();
                file.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner | QFileDevice::ReadGroup | QFileDevice::ExeGroup);
                done({});
                emit changed();
            }
        }
        reply->deleteLater();
    });
}

// ------------------------------------------------------------- linking

void Playit::startLink(std::function<void(const QString&, const QString&)> done)
{
    m_code = QString::fromLatin1(QByteArray::number(QRandomGenerator::global()->generate64(), 16).rightJustified(12, '0').left(12));
    m_polls = 0;
    post("/claim/setup", { { "code", m_code }, { "agent_type", "self-managed" }, { "version", "turbomc-server" } }, {},
         [this, done = std::move(done)](const QString& error, const QJsonValue&) {
             if (!error.isEmpty()) {
                 done(error, {});
                 return;
             }
             m_claimUrl = "https://playit.gg/claim/" + m_code;
             setState("linking", tr("Open the page and approve this program."));
             m_poll.start();
             done({}, m_claimUrl);
         });
}

void Playit::pollLink()
{
    if (m_busy) {
        return;
    }
    if (++m_polls > 300) {  // about 15 minutes
        m_poll.stop();
        m_claimUrl.clear();
        setState("off", tr("The link page expired. Try again."));
        return;
    }
    m_busy = true;
    post("/claim/setup", { { "code", m_code }, { "agent_type", "self-managed" }, { "version", "turbomc-server" } }, {},
         [this](const QString& error, const QJsonValue& data) {
             m_busy = false;
             const QString s = data.toString();
             if (error.isEmpty() && s == "UserAccepted") {
                 m_poll.stop();
                 m_busy = true;
                 post("/claim/exchange", { { "code", m_code } }, {}, [this](const QString& err, const QJsonValue& d) {
                     m_busy = false;
                     const QString key = d.toObject().value("secret_key").toString();
                     if (!err.isEmpty() || key.isEmpty()) {
                         setState("off", tr("Linking failed: %1").arg(err));
                         return;
                     }
                     QDir().mkpath(folder());
                     QFile file(QDir(folder()).filePath("secret.txt"));
                     if (file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
                         file.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner);
                         file.write(key.toUtf8());
                     }
                     m_claimUrl.clear();
                     setState("off", tr("Linked."));
                     reconcile();
                 });
             } else if (s == "UserRejected") {
                 m_poll.stop();
                 m_claimUrl.clear();
                 setState("off", tr("The link was declined."));
             }
         });
}

void Playit::unlink()
{
    stopAgent();
    QFile::remove(QDir(folder()).filePath("secret.txt"));
    m_addresses.clear();
    setState("off", tr("Unlinked."));
}

// ------------------------------------------------------------- tunnels

void Playit::setWanted(const QList<Wanted>& wanted)
{
    m_wanted = wanted;
    reconcile();
}

void Playit::reconcile()
{
    if (m_wanted.isEmpty()) {
        stopAgent();
        if (m_state != "linking") {
            setState("off");
        }
        return;
    }
    if (!linked() || !installed()) {
        setState("error", !linked() ? tr("Link your playit account first.") : tr("Install the playit program first."));
        return;
    }
    createTunnels();
}

void Playit::createTunnels()
{
    setState("starting", tr("Setting up the tunnel..."));
    post("/v1/agents/rundata", {}, secret(), [this](const QString& error, const QJsonValue& data) {
        if (!error.isEmpty()) {
            setState("error", tr("Could not reach playit: %1").arg(error));
            return;
        }
        const auto run = data.toObject();
        m_agentId = run.value("agent_id").toString();
        const auto tunnels = run.value("tunnels").toArray();
        bool creating = false;
        for (const auto& w : m_wanted) {
            const QString name = "turbomc-" + QFileInfo(w.root).fileName();
            bool found = false;
            for (const auto& t : tunnels) {
                const auto o = t.toObject();
                if (o.value("name").toString() == name) {
                    found = true;
                    const QString domain = o.value("assigned_domain").toString();
                    const QString custom = o.value("custom_domain").toString();
                    const QString host = !custom.isEmpty() ? custom : domain;
                    m_addresses[w.root] = host;
                }
            }
            if (!found) {
                creating = true;
                post("/v1/tunnels/create",
                     { { "name", name }, { "tunnel_type", "minecraft-java" }, { "port_type", "tcp" }, { "port_count", 1 },
                       { "origin", QJsonObject{ { "type", "agent" },
                                                { "data", QJsonObject{ { "agent_id", m_agentId }, { "local_ip", "127.0.0.1" }, { "local_port", w.port } } } } },
                       { "enabled", true } },
                     secret(), [this](const QString& err, const QJsonValue&) {
                         if (!err.isEmpty()) {
                             setState("error", tr("Could not create the tunnel: %1").arg(err));
                             return;
                         }
                         createTunnels();  // read it back for the address
                     });
                break;
            }
        }
        if (!creating) {
            startAgent();
        }
    });
}

void Playit::startAgent()
{
    if (m_agent.state() != QProcess::NotRunning) {
        setState("running");
        return;
    }
    QStringList args{ "--secret-path", QDir(folder()).filePath("secret.txt"), "-l", QDir(folder()).filePath("log.txt") };
    m_agent.setProgram(QDir(folder()).filePath("playit"));
    m_agent.setArguments(args);
    m_agent.setWorkingDirectory(folder());
    m_agent.start();
    if (!m_agent.waitForStarted(5000)) {
        setState("error", tr("Could not start the playit program."));
        return;
    }
    setState("running");
}

void Playit::stopAgent()
{
    if (m_agent.state() != QProcess::NotRunning) {
        m_agent.terminate();
        if (!m_agent.waitForFinished(5000)) {
            m_agent.kill();
        }
    }
}

}  // namespace Server
