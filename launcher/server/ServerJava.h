// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QList>
#include <QString>
#include <functional>

namespace Server::Java {

struct Install {
    QString path;  ///< the `java` executable
    int major = 0;
};

/// Java runtimes found on this computer (looked up once, then remembered).
const QList<Install>& installed();
void forget();

/// Picks the runtime for a server that needs `required` (0 = unknown): the exact version if present, otherwise the next
/// newer one. Returns an empty string when none fits.
QString choose(int required, int* chosenMajor = nullptr);

/// Downloads a Java runtime (Eclipse Temurin JRE, from Adoptium) into <data>/java/jre-<major>. `done` gets an empty string
/// on success, otherwise a message. Only on user request; nothing is fetched on its own.
void download(int major, std::function<void(const QString&)> done);

}  // namespace Server::Java
