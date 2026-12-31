# Releasing Lemnos

Released on GitHub only: no Apple or Play account, no notarising, no auto-update. Sandboxes are for testing and are never published.

## Once per machine

1. `make setup-signing`. It creates the keychain `lemnos-signing.keychain-db` with the "Lemnos Dev" certificate and the Android keystore `~/.lemnos/release.keystore`. Safe to run again.
2. Back up the keystore outside this Mac. Without it, installed Android apps can never be updated.
3. For Android, create `.env.local` (git-ignored) with `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `NDK_HOME`, `JAVA_HOME` and `GRADLE_OPTS`.

## A release

1. On a branch, set the version in `src-tauri/tauri.conf.json` and `ui/package.json`, nowhere else.
2. Merge a pull request with a merge commit.
3. Write the notes to a file outside the repository.
4. In the main folder, on an up-to-date `main`: `make release NOTES=<file>`.

`DRY_RUN=1` builds and checks signatures, then stops. `PHONE=1` builds the phone app whatever changed.

The script builds, checks signatures, and waits up to 15 minutes while a chat is working or queued, an AI request is open, or another process has the app's databases open. Then it quits the app, backs up the app and its data to `~/.lemnos/before-X.Y.Z`, installs, updates a connected phone, tags and publishes. It never deletes backups.

It stops rather than guess: on a worktree, changed or unignored build inputs, an installed app that is not the one last released or installed, or a commit that moves during the release. After a failure, run the same command again; it carries on from `target/release-out/X.Y.Z/`. If the app was busy, the release is published but **not installed**: run it again when the app is free.

## The first release

While GitHub has no release and there is no version tag, the same command makes the first release (0.1.0):

```sh
make release NOTES=<file> PHONE_INSTALL=1
```

- The phone app is always built. Its certificate is the one every later release must match.
- With no app in `/Applications/Lemnos.app`, nothing is backed up. An app that is there is backed up, then replaced.
- A connected phone without the app gets it only with `PHONE_INSTALL=1`. Without it: `adb install <apk>`.

Once any release exists this path is refused. If a failed attempt left a tag without a release and `main` has moved, delete the tag here and on GitHub, then run again.

## The phone app

Later releases build it only when something it is made of changed (`scripts/phone-changed.sh <tag>` says which). Otherwise the release carries the last APK under its own version, and a connected phone that missed a release gets it.
