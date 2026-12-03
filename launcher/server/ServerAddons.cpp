// SPDX-License-Identifier: GPL-3.0-only
#include "ServerAddons.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QJsonDocument>
#include <QUrlQuery>

#include "Application.h"
#include "FileSystem.h"
#include "minecraft/MinecraftInstance.h"
#include "net/ChecksumValidator.h"
#include "net/Request.h"

namespace Server {
namespace Addons {

namespace {

const char* const MODRINTH = "https://api.modrinth.com/v2";

QStringList loaderNames(Software software)
{
    switch (software) {
        case Software::Fabric:
            return { "fabric" };
        case Software::Paper:
            return { "paper", "spigot", "bukkit" };
        case Software::Purpur:
            return { "purpur", "paper", "spigot", "bukkit" };
        default:
            return {};
    }
}

QString jsonList(const QStringList& items)
{
    return QString::fromUtf8(QJsonDocument(QJsonArray::fromStringList(items)).toJson(QJsonDocument::Compact));
}

QString metaPath(const QString& folder) { return QDir(folder).filePath(".turbomc-addons.json"); }

QJsonObject loadMeta(const QString& folder)
{
    QFile file(metaPath(folder));
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    return QJsonDocument::fromJson(file.readAll()).object();
}

void saveMeta(const QString& folder, const QJsonObject& meta)
{
    QFile file(metaPath(folder));
    if (file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        file.write(QJsonDocument(meta).toJson());
    }
}

bool safeName(const QString& file)
{
    return !file.isEmpty() && !file.contains('/') && !file.contains('\\') && file != "." && file != "..";
}

}  // namespace

QString folderName(Software software)
{
    switch (software) {
        case Software::Fabric:
            return "mods";
        case Software::Paper:
        case Software::Purpur:
            return "plugins";
        default:
            return {};
    }
}

QString folderPath(MinecraftInstance* instance, Software software)
{
    const QString name = folderName(software);
    return name.isEmpty() ? QString() : QDir(instance->gameRoot()).filePath(name);
}

QList<Entry> list(const QString& folder)
{
    QList<Entry> out;
    const auto meta = loadMeta(folder);
    const auto files = QDir(folder).entryInfoList({ "*.jar", "*.jar.disabled" }, QDir::Files, QDir::Name | QDir::IgnoreCase);
    for (const auto& info : files) {
        Entry e;
        e.enabled = !info.fileName().endsWith(".disabled");
        e.file = e.enabled ? info.fileName() : info.fileName().chopped(QString(".disabled").size());
        e.size = info.size();
        const auto m = meta.value(e.file).toObject();
        e.title = m.value("title").toString(info.completeBaseName().remove(".jar"));
        if (e.title.isEmpty()) {
            e.title = e.file;
        }
        e.version = m.value("version").toString();
        e.project = m.value("project").toString();
        out.append(e);
    }
    return out;
}

bool remove(const QString& folder, const QString& file)
{
    if (!safeName(file)) {
        return false;
    }
    const bool a = QFile::remove(QDir(folder).filePath(file));
    const bool b = QFile::remove(QDir(folder).filePath(file + ".disabled"));
    auto meta = loadMeta(folder);
    meta.remove(file);
    saveMeta(folder, meta);
    return a || b;
}

bool setEnabled(const QString& folder, const QString& file, bool enabled)
{
    if (!safeName(file)) {
        return false;
    }
    const QString on = QDir(folder).filePath(file);
    const QString off = on + ".disabled";
    return enabled ? QFile::rename(off, on) : QFile::rename(on, off);
}

// ------------------------------------------------------------------ search

void SearchTask::executeTask()
{
    setStatus(tr("Searching Modrinth"));
    const bool plugins = m_software != Software::Fabric;
    QJsonArray facets;
    facets.append(QJsonArray{ plugins ? "project_type:plugin" : "project_type:mod" });
    QJsonArray loaders;
    for (const auto& l : loaderNames(m_software)) {
        loaders.append("categories:" + l);
    }
    if (!loaders.isEmpty()) {
        facets.append(loaders);
    }
    if (!m_mc.isEmpty()) {
        facets.append(QJsonArray{ "versions:" + m_mc });
    }
    if (!plugins) {
        // mods that can't run on a server are no use here
        facets.append(QJsonArray{ "server_side:required", "server_side:optional" });
    }
    QUrl url(QString("%1/search").arg(MODRINTH));
    QUrlQuery query;
    query.addQueryItem("query", m_query);
    query.addQueryItem("facets", QString::fromUtf8(QJsonDocument(facets).toJson(QJsonDocument::Compact)));
    query.addQueryItem("limit", "20");
    query.addQueryItem("offset", QString::number(m_offset));
    query.addQueryItem("index", m_query.isEmpty() ? "downloads" : "relevance");
    url.setQuery(query);
    getJson(url, [this](const QJsonDocument& doc) {
        const auto root = doc.object();
        m_total = root.value("total_hits").toInt();
        for (const auto& v : root.value("hits").toArray()) {
            const auto o = v.toObject();
            m_results.append(QJsonObject{ { "project", o.value("project_id").toString() },
                                          { "slug", o.value("slug").toString() },
                                          { "title", o.value("title").toString() },
                                          { "author", o.value("author").toString() },
                                          { "description", o.value("description").toString() },
                                          { "downloads", o.value("downloads").toDouble() } });
        }
        emitSucceeded();
    });
}

// ------------------------------------------------------------------ install

void InstallTask::executeTask()
{
    m_folder = folderPath(m_instance, m_software);
    if (m_folder.isEmpty()) {
        emitFailed(tr("This server software can't use mods or plugins."));
        return;
    }
    if (!FS::ensureFolderPathExists(m_folder)) {
        emitFailed(tr("Could not create %1").arg(m_folder));
        return;
    }
    m_queue << m_project;
    next();
}

void InstallTask::next()
{
    if (m_queue.isEmpty()) {
        emitSucceeded();
        return;
    }
    const QString project = m_queue.takeFirst();
    if (m_done.contains(project)) {
        next();
        return;
    }
    m_done << project;
    const bool isRoot = project == m_project;
    setStatus(isRoot ? tr("Looking up %1").arg(m_title.isEmpty() ? project : m_title) : tr("Looking up a required add-on"));

    QUrl url(QString("%1/project/%2/version").arg(MODRINTH, project));
    QUrlQuery query;
    query.addQueryItem("loaders", jsonList(loaderNames(m_software)));
    query.addQueryItem("game_versions", jsonList({ m_mc }));
    url.setQuery(query);
    getJson(url, [this, project, isRoot](const QJsonDocument& doc) {
        const auto versions = doc.array();
        if (versions.isEmpty()) {
            emitFailed(isRoot ? tr("Nothing for Minecraft %1 is available for this one.").arg(m_mc)
                              : tr("A required add-on has nothing for Minecraft %1.").arg(m_mc));
            return;
        }
        // prefer a release over a beta/alpha
        QJsonObject chosen = versions.first().toObject();
        for (const auto& v : versions) {
            if (v.toObject().value("version_type").toString() == "release") {
                chosen = v.toObject();
                break;
            }
        }
        for (const auto& d : chosen.value("dependencies").toArray()) {
            const auto dep = d.toObject();
            if (dep.value("dependency_type").toString() == "required" && !dep.value("project_id").toString().isEmpty()) {
                m_queue << dep.value("project_id").toString();
            }
        }
        download(chosen, project, isRoot ? m_title : QString());
    });
}

void InstallTask::download(const QJsonObject& version, const QString& project, const QString& title)
{
    QJsonObject file;
    for (const auto& f : version.value("files").toArray()) {
        if (file.isEmpty() || f.toObject().value("primary").toBool()) {
            file = f.toObject();
        }
    }
    const QString name = file.value("filename").toString();
    if (!safeName(name) || !name.endsWith(".jar")) {
        emitFailed(tr("The download for this add-on isn't a plain .jar file."));
        return;
    }
    // drop an older copy of the same project first (an update)
    auto meta = loadMeta(m_folder);
    for (auto it = meta.begin(); it != meta.end(); ++it) {
        if (it.value().toObject().value("project").toString() == project && it.key() != name) {
            remove(m_folder, it.key());
        }
    }
    meta = loadMeta(m_folder);

    m_job = makeShared<NetJob>(tr("Downloading %1").arg(name), APPLICATION->network());
    auto request = Net::Request::makeFile(QUrl(file.value("url").toString()), QDir(m_folder).filePath(name));
    const auto hashes = file.value("hashes").toObject();
    if (!hashes.value("sha512").toString().isEmpty()) {
        request->addValidator(new Net::ChecksumValidator(QCryptographicHash::Sha512, hashes.value("sha512").toString()));
    } else if (!hashes.value("sha1").toString().isEmpty()) {
        request->addValidator(new Net::ChecksumValidator(QCryptographicHash::Sha1, hashes.value("sha1").toString()));
    }
    m_job->addNetAction(request);
    setStatus(tr("Downloading %1").arg(name));
    connect(m_job.get(), &Task::succeeded, this, [this, name, project, title, version] {
        auto meta = loadMeta(m_folder);
        meta[name] = QJsonObject{ { "project", project }, { "title", title.isEmpty() ? QString(name).remove(".jar") : title },
                                  { "version", version.value("version_number").toString() } };
        saveMeta(m_folder, meta);
        next();
    });
    connect(m_job.get(), &Task::failed, this, [this](const QString& reason) { emitFailed(reason); });
    connect(m_job.get(), &Task::aborted, this, [this] { emitAborted(); });
    connect(m_job.get(), &Task::progress, this, &Task::setProgress);
    m_job->start();
}

bool InstallTask::abort()
{
    bool ok = true;
    if (m_job && m_job->isRunning()) {
        ok = m_job->abort();
    }
    return Task::abort() && ok;
}

}  // namespace Addons
}  // namespace Server
