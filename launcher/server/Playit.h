// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <functional>

class QNetworkReply;

namespace Server {

/// Manages a playit.gg tunnel so friends can join without port forwarding.
///
/// Nothing here runs unless the person links their account, and the playit program only runs
/// while a server that has a tunnel switched on is running.
class Playit : public QObject {
    Q_OBJECT
   public:
    explicit Playit(QObject* parent = nullptr);
    ~Playit() override;

    using Done = std::function<void(const QString& error)>;

    QString folder() const;
    bool installed() const;
    bool linked() const;
    QJsonObject status() const;

    /// Downloads the playit program from its official GitHub releases.
    void install(Done done);
    /// Starts the account-link flow; the callback gets the page the person must open.
    void startLink(std::function<void(const QString& error, const QString& url)> done);
    void unlink();

    /// A server's tunnel: settings live in `playit.json` in the server's folder.
    static QJsonObject serverConfig(const QString& instanceRoot);
    static bool setServerConfig(const QString& instanceRoot, const QJsonObject& config);

    /// Called when a server starts or stops. `wanted` lists the servers that need a tunnel right now:
    /// instance root, local port.
    struct Wanted {
        QString root;
        QString name;
        int port = 25565;
    };
    void setWanted(const QList<Wanted>& wanted);
    /// The public address for a server, once the tunnel exists. Empty if unknown.
    QString addressFor(const QString& instanceRoot) const;

   signals:
    void changed();

   private:
    using JsonDone = std::function<void(const QString& error, const QJsonValue& data)>;
    void post(const QString& path, const QJsonObject& body, const QString& key, JsonDone done);
    QString secret() const;
    void pollLink();
    void reconcile();
    void createTunnels();
    void startAgent();
    void stopAgent();
    void setState(const QString& state, const QString& message = QString());

    QTimer m_poll;
    QString m_code;
    int m_polls = 0;
    QProcess m_agent;
    QList<Wanted> m_wanted;
    QString m_state = "off";
    QString m_message;
    QString m_claimUrl;
    QString m_tunnelUrl;
    QString m_agentId;
    QHash<QString, QString> m_addresses;  // instance root -> address
    bool m_busy = false;
};

}  // namespace Server
