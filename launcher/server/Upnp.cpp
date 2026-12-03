// SPDX-License-Identifier: GPL-3.0-only
#include "Upnp.h"

#include <QHostAddress>
#include <QNetworkAccessManager>
#include <QNetworkDatagram>
#include <QNetworkProxy>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QRegularExpression>
#include <QTimer>
#include <QUdpSocket>
#include <QXmlStreamReader>
#include <memory>

#include "Application.h"

namespace Server {

namespace {
const char* kSearchTarget = "urn:schemas-upnp-org:device:InternetGatewayDevice:1";

/// The router is on the local network: never send these requests through the configured web proxy.
QNetworkAccessManager* lanNetwork(QObject* parent)
{
    auto* nam = new QNetworkAccessManager(parent);
    nam->setProxy(QNetworkProxy::NoProxy);
    return nam;
}

QString xmlEscape(const QString& s)
{
    return s.toHtmlEscaped();
}
}  // namespace

Upnp::Upnp(QObject* parent) : QObject(parent), m_nam(lanNetwork(this)) {}

void Upnp::discover(std::function<void(const QString&, const QUrl&)> next)
{
    const QByteArray forced = qgetenv("TURBOMC_UPNP_URL");
    if (!forced.isEmpty()) {
        next({}, QUrl(QString::fromLocal8Bit(forced)));
        return;
    }
    auto* socket = new QUdpSocket(this);
    auto fired = std::make_shared<bool>(false);
    auto finish = [socket, fired, next](const QString& error, const QUrl& url) {
        if (*fired) {
            return;
        }
        *fired = true;
        socket->deleteLater();
        next(error, url);
    };
    connect(socket, &QUdpSocket::readyRead, socket, [socket, finish] {
        while (socket->hasPendingDatagrams()) {
            const QByteArray data = socket->receiveDatagram().data();
            static const QRegularExpression re("^LOCATION:\\s*(\\S+)", QRegularExpression::CaseInsensitiveOption | QRegularExpression::MultilineOption);
            const auto match = re.match(QString::fromLatin1(data));
            if (match.hasMatch()) {
                finish({}, QUrl(match.captured(1)));
                return;
            }
        }
    });
    if (!socket->bind(QHostAddress::AnyIPv4, 0)) {
        finish(tr("Could not use the network to look for a router."), {});
        return;
    }
    const QByteArray search = QByteArray("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: ") + kSearchTarget + "\r\n\r\n";
    for (int i = 0; i < 2; ++i) {
        socket->writeDatagram(search, QHostAddress("239.255.255.250"), 1900);
    }
    QTimer::singleShot(3500, socket, [finish] { finish(QObject::tr("No router answered. It may not support UPnP, or UPnP is switched off in its settings."), {}); });
}

void Upnp::describe(const QUrl& location, std::function<void(const QString&, const Gateway&)> next)
{
    QNetworkRequest request(location);
    request.setTransferTimeout(8000);
    auto* reply = m_nam->get(request);
    connect(reply, &QNetworkReply::finished, this, [this, reply, location, next] {
        reply->deleteLater();
        if (reply->error() != QNetworkReply::NoError) {
            next(tr("Could not read the router's description: %1").arg(reply->errorString()), {});
            return;
        }
        QXmlStreamReader xml(reply->readAll());
        Gateway gw;
        QString type, control;
        while (!xml.atEnd()) {
            xml.readNext();
            if (!xml.isStartElement()) {
                continue;
            }
            if (xml.name() == QLatin1String("serviceType")) {
                type = xml.readElementText().trimmed();
            } else if (xml.name() == QLatin1String("controlURL")) {
                control = xml.readElementText().trimmed();
                if (type.contains("WANIPConnection") || type.contains("WANPPPConnection")) {
                    gw.service = type;
                    gw.control = location.resolved(QUrl(control));
                    break;
                }
            }
        }
        if (!gw.control.isValid() || gw.service.isEmpty()) {
            next(tr("The router has no port-forwarding service."), {});
            return;
        }
        // the address of this computer on the network that reaches the router
        QUdpSocket probe;
        probe.connectToHost(location.host(), quint16(location.port(80)));
        gw.localAddress = probe.localAddress().toString();
        if (gw.localAddress.isEmpty() || probe.localAddress().isNull()) {
            next(tr("Could not work out this computer's address on your network."), {});
            return;
        }
        next({}, gw);
    });
}

void Upnp::withGateway(std::function<void(const QString&, const Gateway&)> next)
{
    if (m_have) {
        next({}, m_gateway);
        return;
    }
    discover([this, next](const QString& error, const QUrl& location) {
        if (!error.isEmpty()) {
            next(error, {});
            return;
        }
        describe(location, [this, next](const QString& err, const Gateway& gw) {
            if (err.isEmpty()) {
                m_gateway = gw;
                m_have = true;
            }
            next(err, gw);
        });
    });
}

void Upnp::soap(const Gateway& gw, const QString& action, const QString& args, std::function<void(const QString&, const QString&)> next)
{
    const QString body = QString("<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" "
                                 "s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:%1 xmlns:u=\"%2\">%3</u:%1></s:Body></s:Envelope>")
                             .arg(action, gw.service, args);
    QNetworkRequest request(gw.control);
    request.setHeader(QNetworkRequest::ContentTypeHeader, "text/xml; charset=\"utf-8\"");
    request.setRawHeader("SOAPAction", QString("\"%1#%2\"").arg(gw.service, action).toUtf8());
    request.setTransferTimeout(8000);
    auto* reply = m_nam->post(request, body.toUtf8());
    connect(reply, &QNetworkReply::finished, this, [reply, next] {
        reply->deleteLater();
        const QString text = QString::fromUtf8(reply->readAll());
        if (reply->error() != QNetworkReply::NoError) {
            static const QRegularExpression re("<errorDescription>([^<]*)</errorDescription>");
            const auto match = re.match(text);
            next(match.hasMatch() ? match.captured(1) : reply->errorString(), text);
            return;
        }
        next({}, text);
    });
}

void Upnp::open(int port, const QString& description, Done done)
{
    withGateway([this, port, description, done](const QString& error, const Gateway& gw) {
        if (!error.isEmpty()) {
            done(error, {});
            return;
        }
        const QString args = QString("<NewRemoteHost></NewRemoteHost><NewExternalPort>%1</NewExternalPort><NewProtocol>TCP</NewProtocol>"
                                     "<NewInternalPort>%1</NewInternalPort><NewInternalClient>%2</NewInternalClient><NewEnabled>1</NewEnabled>"
                                     "<NewPortMappingDescription>%3</NewPortMappingDescription><NewLeaseDuration>0</NewLeaseDuration>")
                                 .arg(port)
                                 .arg(gw.localAddress, xmlEscape(description));
        soap(gw, "AddPortMapping", args, [this, gw, done](const QString& err, const QString&) {
            if (!err.isEmpty()) {
                done(tr("The router refused: %1").arg(err), {});
                return;
            }
            soap(gw, "GetExternalIPAddress", {}, [done](const QString&, const QString& body) {
                static const QRegularExpression re("<NewExternalIPAddress>([^<]*)</NewExternalIPAddress>");
                const auto match = re.match(body);
                done({}, match.hasMatch() ? match.captured(1) : QString());
            });
        });
    });
}

void Upnp::close(int port, Done done)
{
    withGateway([this, port, done](const QString& error, const Gateway& gw) {
        if (!error.isEmpty()) {
            done(error, {});
            return;
        }
        const QString args = QString("<NewRemoteHost></NewRemoteHost><NewExternalPort>%1</NewExternalPort><NewProtocol>TCP</NewProtocol>").arg(port);
        soap(gw, "DeletePortMapping", args, [done](const QString& err, const QString&) { done(err, {}); });
    });
}

}  // namespace Server
