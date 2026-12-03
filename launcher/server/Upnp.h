// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QObject>
#include <QString>
#include <QUrl>
#include <functional>

class QNetworkAccessManager;

namespace Server {

/// Opens and closes a port on the home router with UPnP (Internet Gateway Device), so friends can join without
/// port forwarding. Only ever done on request: nothing is opened automatically.
///
/// `TURBOMC_UPNP_URL` skips the search and talks to the device description at that URL (for testing).
class Upnp : public QObject {
    Q_OBJECT
   public:
    explicit Upnp(QObject* parent = nullptr);

    using Done = std::function<void(const QString& error, const QString& externalIp)>;

    /// Opens TCP `port` to this computer. The callback gets the router's public address when it reports one.
    void open(int port, const QString& description, Done done);
    void close(int port, Done done);

   private:
    struct Gateway {
        QUrl control;
        QString service;
        QString localAddress;
    };
    void withGateway(std::function<void(const QString& error, const Gateway&)> next);
    void discover(std::function<void(const QString& error, const QUrl& location)> next);
    void describe(const QUrl& location, std::function<void(const QString& error, const Gateway&)> next);
    void soap(const Gateway& gw, const QString& action, const QString& args, std::function<void(const QString& error, const QString& body)> next);

    QNetworkAccessManager* m_nam = nullptr;
    Gateway m_gateway;
    bool m_have = false;
};

}  // namespace Server
