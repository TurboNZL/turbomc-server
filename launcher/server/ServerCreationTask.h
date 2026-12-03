// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <memory>

#include "InstanceTask.h"
#include "minecraft/MinecraftInstance.h"
#include "server/ServerInstallTask.h"
#include "server/ServerImport.h"
#include "server/ServerTypes.h"

namespace Server {

/// Creates a new server instance in the staging folder and installs the chosen software into it.
class CreationTask final : public InstanceTask {
    Q_OBJECT
   public:
    CreationTask(Software software, QString mcVersion) : m_software(software), m_mcVersion(std::move(mcVersion)) {}

    void executeTask() override;
    bool abort() override;

   private:
    Software m_software;
    QString m_mcVersion;
    std::unique_ptr<MinecraftInstance> m_instance;
    shared_qobject_ptr<InstallTask> m_install;
};

/// Adds a server folder the user already has. Nothing is copied: the instance links to the folder, so the files stay
/// where they are (and removing the server from the list never deletes them).
class ImportTask final : public InstanceTask {
    Q_OBJECT
   public:
    explicit ImportTask(FolderInfo info) : m_info(std::move(info)) {}
    void executeTask() override;

   private:
    FolderInfo m_info;
    std::unique_ptr<MinecraftInstance> m_instance;
};

}  // namespace Server
