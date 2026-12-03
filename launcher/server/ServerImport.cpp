// SPDX-License-Identifier: GPL-3.0-only
#include "ServerImport.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QRegularExpression>

#include "ServerProcess.h"

namespace Server {

namespace {

QString readTextFile(const QString& path, qint64 max = 64 * 1024)
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return {};
    }
    return QString::fromUtf8(f.read(max));
}

/// First capture of `re` in `text`, or empty.
QString firstMatch(const QString& text, const QString& re)
{
    const auto m = QRegularExpression(re).match(text);
    return m.hasMatch() ? m.captured(1) : QString();
}

int megabytes(const QString& number, const QString& unit)
{
    const int n = number.toInt();
    return unit.compare("g", Qt::CaseInsensitive) == 0 ? n * 1024 : n;
}

}  // namespace

int javaForMinecraft(const QString& version)
{
    static const QRegularExpression re("^(\\d+)\\.(\\d+)(?:\\.(\\d+))?");
    const auto m = re.match(version);
    if (!m.hasMatch()) {
        return 0;
    }
    const int a = m.captured(1).toInt();
    const int b = m.captured(2).toInt();
    const int c = m.captured(3).toInt();
    if (a >= 26) {
        return 25;  // Minecraft's year-based versions (26.1 and on)
    }
    if (a != 1) {
        return 0;
    }
    if (b <= 16) {
        return 8;
    }
    if (b == 17) {
        return 17;
    }
    if (b < 20 || (b == 20 && c < 5)) {
        return 17;
    }
    return 21;
}

QJsonObject FolderInfo::toJson() const
{
    return QJsonObject{ { "error", error },
                        { "path", path },
                        { "name", name },
                        { "jar", jar },
                        { "software", softwareKey(software) },
                        { "softwareName", softwareName(software) },
                        { "version", version },
                        { "javaMajor", javaMajor },
                        { "minMem", minMem },
                        { "maxMem", maxMem },
                        { "jvmArgs", QJsonArray::fromStringList(jvmArgs) },
                        { "script", script },
                        { "eula", eula } };
}

FolderInfo inspectFolder(const QString& rawPath)
{
    FolderInfo info;
    QString path = rawPath.trimmed();
    if (path.startsWith("~/") || path == "~") {
        path = QDir::homePath() + path.mid(1);
    }
    const QFileInfo dir(path);
    if (path.isEmpty() || !dir.exists() || !dir.isDir()) {
        info.error = QObject::tr("That folder does not exist.");
        return info;
    }
    info.path = dir.canonicalFilePath();
    info.name = QFileInfo(info.path).fileName();
    const QDir root(info.path);
    info.eula = Process::eulaAccepted(info.path);

    // 1. the start script, if there is one: it knows the jar, the memory and any extra flags
    QString scriptJar;
    for (const char* script : { "start.sh", "run.sh", "launch.sh", "startserver.sh", "start.bat", "run.bat" }) {
        const QString text = readTextFile(root.filePath(script));
        if (text.isEmpty()) {
            continue;
        }
        // the line that starts java (continuations joined)
        const QString joined = QString(text).replace(QRegularExpression("\\\\\\s*\\n"), " ");
        QString line;
        for (const QString& l : joined.split('\n')) {
            if (l.contains(QRegularExpression("\\bjava\\b")) && l.contains("-jar")) {
                line = l;
                break;
            }
        }
        if (line.isEmpty()) {
            continue;
        }
        info.script = script;
        scriptJar = firstMatch(line, "-jar\\s+\"?([^\\s\"]+\\.jar)\"?");
        const auto xms = QRegularExpression("-Xms(\\d+)([MmGg])").match(line);
        const auto xmx = QRegularExpression("-Xmx(\\d+)([MmGg])").match(line);
        if (xms.hasMatch()) {
            info.minMem = megabytes(xms.captured(1), xms.captured(2));
        }
        if (xmx.hasMatch()) {
            info.maxMem = megabytes(xmx.captured(1), xmx.captured(2));
        }
        // flags between `java` and `-jar` that are not the memory ones
        const int javaAt = line.indexOf(QRegularExpression("\\bjava\\b"));
        const int jarAt = line.indexOf("-jar");
        if (javaAt >= 0 && jarAt > javaAt) {
            for (const QString& tok : line.mid(javaAt + 4, jarAt - javaAt - 4).split(QRegularExpression("\\s+"), Qt::SkipEmptyParts)) {
                if (tok.startsWith("-") && !tok.startsWith("-Xms") && !tok.startsWith("-Xmx") && !tok.contains('$')) {
                    info.jvmArgs << tok;
                }
            }
        }
        break;
    }

    // 2. Forge-style servers run from a script with argument files; those are not supported yet
    if (QFileInfo::exists(root.filePath("user_jvm_args.txt")) || QFileInfo::exists(root.filePath("libraries/net/minecraftforge")) ||
        QFileInfo::exists(root.filePath("libraries/net/neoforged"))) {
        info.error = QObject::tr("This looks like a Forge or NeoForge server. Those are not supported yet (Vanilla, Paper, Purpur and Fabric are).");
        return info;
    }

    // 3. the jar
    const QStringList jars = root.entryList({ "*.jar" }, QDir::Files, QDir::Name);
    auto pick = [&](const QString& pattern) {
        const QRegularExpression re(pattern, QRegularExpression::CaseInsensitiveOption);
        for (const QString& j : jars) {
            if (re.match(j).hasMatch()) {
                return j;
            }
        }
        return QString();
    };
    if (!scriptJar.isEmpty() && QFileInfo::exists(root.filePath(scriptJar))) {
        info.jar = scriptJar;
    } else if (!(info.jar = pick("^fabric-server.*\\.jar$")).isEmpty()) {
    } else if (!(info.jar = pick("^paper.*\\.jar$")).isEmpty()) {
    } else if (!(info.jar = pick("^purpur.*\\.jar$")).isEmpty()) {
    } else if (!(info.jar = pick("^server\\.jar$")).isEmpty()) {
    } else if (!(info.jar = pick("^minecraft_server.*\\.jar$")).isEmpty()) {
    } else if (jars.size() == 1) {
        info.jar = jars.first();
    } else {
        info.error = jars.isEmpty() ? QObject::tr("There is no server .jar in that folder.")
                                    : QObject::tr("There are several .jar files and none looks like the server. Add a start.sh that runs the right one.");
        return info;
    }

    // 4. which software, and which Minecraft version
    const QString jarLower = info.jar.toLower();
    if (jarLower.contains("fabric") || QFileInfo::exists(root.filePath(".fabric")) || QFileInfo::exists(root.filePath("fabricloader.log"))) {
        info.software = Software::Fabric;
        info.version = firstMatch(info.jar, "mc\\.([0-9][^-]*?)-loader");
    } else if (jarLower.contains("purpur")) {
        info.software = Software::Purpur;
        info.version = firstMatch(info.jar, "purpur-([0-9][0-9.]*)-");
    } else if (jarLower.contains("paper") || QFileInfo::exists(root.filePath("config/paper-global.yml")) || QFileInfo::exists(root.filePath("paper.yml"))) {
        info.software = Software::Paper;
        info.version = firstMatch(info.jar, "paper-([0-9][0-9.]*)-");
    } else {
        info.software = Software::Vanilla;
        info.version = firstMatch(info.jar, "minecraft_server\\.([0-9][^\\s]*?)\\.jar");
    }
    if (info.version.isEmpty()) {
        // a single folder under versions/ names the version (vanilla and Paper bundles)
        const QStringList versions = QDir(root.filePath("versions")).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        if (versions.size() == 1) {
            info.version = versions.first();
        }
    }
    if (info.version.isEmpty()) {
        // the last time the server ran, it said which version it was
        const QString log = readTextFile(root.filePath("logs/latest.log"), 32 * 1024);
        info.version = firstMatch(log, "Starting minecraft server version (\\S+)");
    }
    info.javaMajor = javaForMinecraft(info.version);
    return info;
}

}  // namespace Server
