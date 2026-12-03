// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QString>
#include <QStringList>

#include "ServerTypes.h"

namespace Server {

/// What we could tell about a server folder somebody already has, without running anything.
struct FolderInfo {
    QString error;  ///< empty when the folder can be imported
    QString path;
    QString name;  ///< suggested name (the folder's name)
    QString jar;   ///< the jar to run, as a file name in the folder
    Software software = Software::Vanilla;
    QString version;     ///< Minecraft version, empty when unknown
    int javaMajor = 0;   ///< Java the version needs, 0 when unknown
    int minMem = 0;      ///< MB, from the start script (0: none given)
    int maxMem = 0;
    QStringList jvmArgs;  ///< extra Java flags from the start script (not memory)
    QString script;       ///< the start script that was read, if any
    bool eula = false;

    QJsonObject toJson() const;
};

/// Looks at `path` (a leading `~` is expanded): which jar, which software, which version, and the settings in its
/// start script. Reads files only.
FolderInfo inspectFolder(const QString& path);

/// The Java a Minecraft version needs at least (8, 16, 17, 21, 25), or 0 when the version is not understood.
int javaForMinecraft(const QString& version);

}  // namespace Server
