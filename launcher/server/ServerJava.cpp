// SPDX-License-Identifier: GPL-3.0-only
#include "ServerJava.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QProcess>
#include <QSysInfo>
#include <memory>
#include <QRegularExpression>
#include <QStandardPaths>
#include <algorithm>

#include "Application.h"

namespace Server::Java {

namespace {

QList<Install> s_installed;
bool s_scanned = false;

/// "1.8.0_392" -> 8, "17.0.9" -> 17, "21" -> 21
int majorFromVersion(const QString& version)
{
    const auto parts = version.split(QRegularExpression("[._+-]"), Qt::SkipEmptyParts);
    if (parts.isEmpty()) {
        return 0;
    }
    int first = parts[0].toInt();
    if (first == 1 && parts.size() > 1) {
        return parts[1].toInt();
    }
    return first;
}

int detectMajor(const QString& javaExe)
{
    // the `release` file next to bin/ is the quick way
    QFileInfo real(QFileInfo(javaExe).canonicalFilePath());
    const QDir home = QDir(real.absolutePath()).filePath("..");
    QFile release(QDir::cleanPath(home.absolutePath() + "/release"));
    if (release.open(QIODevice::ReadOnly | QIODevice::Text)) {
        static const QRegularExpression re("^JAVA_VERSION=\"?([^\"\\n]+)\"?", QRegularExpression::MultilineOption);
        const auto match = re.match(QString::fromUtf8(release.readAll()));
        if (match.hasMatch()) {
            return majorFromVersion(match.captured(1));
        }
    }
    QProcess p;
    p.start(javaExe, { "-version" });
    if (!p.waitForFinished(5000)) {
        p.kill();
        return 0;
    }
    static const QRegularExpression re("version \"([^\"]+)\"");
    const auto match = re.match(QString::fromUtf8(p.readAllStandardError()));
    return match.hasMatch() ? majorFromVersion(match.captured(1)) : 0;
}

void scan()
{
    QStringList roots;
    const QStringList patterns = { "/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt/java", "/opt", QDir::homePath() + "/.jdks",
                                   QDir::homePath() + "/.sdkman/candidates/java", APPLICATION->dataRoot() + "/java" };
    for (const QString& pattern : patterns) {
        QDir dir(pattern);
        for (const auto& entry : dir.entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
            roots << dir.filePath(entry);
        }
    }
    const QByteArray javaHome = qgetenv("JAVA_HOME");
    if (!javaHome.isEmpty()) {
        roots << QString::fromLocal8Bit(javaHome);
    }
    QStringList exes;
    for (const auto& root : roots) {
        const QString exe = QDir(root).filePath("bin/java");
        if (QFileInfo(exe).isExecutable()) {
            exes << exe;
        }
    }
    const QString onPath = QStandardPaths::findExecutable("java");
    if (!onPath.isEmpty()) {
        exes << onPath;
    }

    QSet<QString> seen;
    s_installed.clear();
    for (const auto& exe : exes) {
        const QString real = QFileInfo(exe).canonicalFilePath();
        if (real.isEmpty() || seen.contains(real)) {
            continue;
        }
        seen.insert(real);
        const int major = detectMajor(exe);
        if (major > 0) {
            s_installed.append({ exe, major });
        }
    }
    std::sort(s_installed.begin(), s_installed.end(), [](const Install& a, const Install& b) { return a.major < b.major; });
    s_scanned = true;
}

}  // namespace

const QList<Install>& installed()
{
    if (!s_scanned) {
        scan();
    }
    return s_installed;
}

void forget()
{
    s_scanned = false;
}

QString choose(int required, int* chosenMajor)
{
    const auto& all = installed();
    if (all.isEmpty()) {
        return QString();
    }
    if (required <= 0) {
        // unknown: the newest runtime is the safest guess
        if (chosenMajor) {
            *chosenMajor = all.last().major;
        }
        return all.last().path;
    }
    for (const auto& java : all) {
        if (java.major >= required) {
            if (chosenMajor) {
                *chosenMajor = java.major;
            }
            return java.path;
        }
    }
    return QString();
}

void download(int major, std::function<void(const QString&)> done)
{
#ifndef Q_OS_LINUX
    Q_UNUSED(major);
    done(QObject::tr("Automatic Java download is only available on Linux so far. Install a Java runtime yourself."));
    return;
#else
    const QString arch = QSysInfo::currentCpuArchitecture() == "arm64" ? "aarch64" : "x64";
    const QString javaRoot = APPLICATION->dataRoot() + "/java";
    if (major < 8 || !QDir().mkpath(javaRoot)) {
        done(QObject::tr("Could not prepare the Java folder."));
        return;
    }
    QUrl url(QString("https://api.adoptium.net/v3/binary/latest/%1/ga/linux/%2/jre/hotspot/normal/eclipse").arg(major).arg(arch));
    QNetworkRequest request(url);
    request.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
    auto* reply = APPLICATION->network()->get(request);
    auto finish = std::make_shared<std::function<void(const QString&)>>(std::move(done));
    QObject::connect(reply, &QNetworkReply::finished, reply, [reply, major, javaRoot, finish] {
        reply->deleteLater();
        if (reply->error() != QNetworkReply::NoError) {
            (*finish)(QObject::tr("Could not download Java %1: %2").arg(major).arg(reply->errorString()));
            return;
        }
        const QByteArray data = reply->readAll();
        const QString work = javaRoot + QString("/.download-%1").arg(major);
        QDir(work).removeRecursively();
        QDir().mkpath(work);
        QFile archive(work + "/jre.tar.gz");
        if (data.size() < 10 * 1000 * 1000 || !archive.open(QIODevice::WriteOnly)) {
            QDir(work).removeRecursively();
            (*finish)(QObject::tr("The Java download looked wrong."));
            return;
        }
        archive.write(data);
        archive.close();
        auto* tar = new QProcess();
        tar->setWorkingDirectory(work);
        QObject::connect(tar, &QProcess::finished, tar, [tar, work, javaRoot, major, finish](int code, QProcess::ExitStatus) {
            tar->deleteLater();
            QString error;
            if (code != 0) {
                error = QObject::tr("Could not unpack Java: %1").arg(QString::fromLocal8Bit(tar->readAllStandardError()).trimmed());
            } else {
                QString inner;
                for (const auto& entry : QDir(work).entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
                    if (QFileInfo(work + "/" + entry + "/bin/java").exists()) {
                        inner = entry;
                    }
                }
                const QString target = javaRoot + QString("/jre-%1").arg(major);
                QDir(target).removeRecursively();
                if (inner.isEmpty() || !QDir().rename(work + "/" + inner, target)) {
                    error = QObject::tr("The Java download did not contain a runtime.");
                }
            }
            QDir(work).removeRecursively();
            if (error.isEmpty()) {
                forget();
            }
            (*finish)(error);
        });
        QObject::connect(tar, &QProcess::errorOccurred, tar, [tar, work, finish](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart) {
                tar->deleteLater();
                QDir(work).removeRecursively();
                (*finish)(QObject::tr("Could not run tar to unpack Java."));
            }
        });
        tar->start("tar", { "-xzf", "jre.tar.gz" });
    });
#endif
}

}  // namespace Server::Java
