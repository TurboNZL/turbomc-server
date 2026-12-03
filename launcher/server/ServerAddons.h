// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QStringList>

#include "net/NetJob.h"
#include "server/ServerLookup.h"
#include "server/ServerTypes.h"

class MinecraftInstance;

namespace Server {
namespace Addons {

/// "mods" for Fabric, "plugins" for the Bukkit family, empty for software that loads neither.
QString folderName(Software software);
QString folderPath(MinecraftInstance* instance, Software software);

struct Entry {
    QString file;     ///< file name on disk, ".disabled" removed
    QString title;    ///< from Modrinth when we installed it, else the file name
    QString version;  ///< version number, may be empty
    QString project;  ///< Modrinth project id, empty if installed by hand
    qint64 size = 0;
    bool enabled = true;
};

QList<Entry> list(const QString& folder);
bool remove(const QString& folder, const QString& file);
bool setEnabled(const QString& folder, const QString& file, bool enabled);

/// Searches Modrinth for things that run on this software and Minecraft version.
class SearchTask : public HttpTask {
    Q_OBJECT
   public:
    SearchTask(Software software, QString mcVersion, QString query, int offset)
        : m_software(software), m_mc(std::move(mcVersion)), m_query(std::move(query)), m_offset(offset)
    {}
    QJsonArray results() const { return m_results; }
    int total() const { return m_total; }

   protected:
    void executeTask() override;

   private:
    Software m_software;
    QString m_mc, m_query;
    int m_offset;
    QJsonArray m_results;
    int m_total = 0;
};

/// Installs the newest compatible version of a Modrinth project, plus the projects it requires.
class InstallTask : public HttpTask {
    Q_OBJECT
   public:
    InstallTask(MinecraftInstance* instance, Software software, QString mcVersion, QString project, QString title)
        : m_instance(instance), m_software(software), m_mc(std::move(mcVersion)), m_project(std::move(project)), m_title(std::move(title))
    {}
    bool abort() override;

   protected:
    void executeTask() override;

   private:
    void next();
    void download(const QJsonObject& version, const QString& project, const QString& title);

    MinecraftInstance* m_instance;
    Software m_software;
    QString m_mc, m_project, m_title;
    QStringList m_queue, m_done;
    QString m_folder;
    NetJob::Ptr m_job;
};

}  // namespace Addons
}  // namespace Server
