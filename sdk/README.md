<p align="center">
  <img src="https://reseam.app/logo.svg" alt="Reseam logo" width="96">
</p>

<h1 align="center">Reseam SDK</h1>

The entry point for apps that patch. Reseam Manager, the `reseam` CLI, and the browser patcher all call it. It opens an app, reads patch bundles, checks their signers, runs the patches, and writes a signed APK.

This crate is the Rust service. [`sdk/native`](native/) exports it to Kotlin through BoltFFI, and [`sdk-kotlin/`](../sdk-kotlin/) publishes that as `app.reseam:reseam-sdk`. [`sdk/browser`](browser/) builds it for WebAssembly, used by [`@reseam/browser`](../browser/).

## API

The types come from [`crates/model`](../crates/model/). Bundle authoring (the signing key, manifest checks, packing and signing behind `reseam bundle`) is in the Rust `authoring` module only.

| Call | What it does |
|---|---|
| `inspect(InspectRequest)` | Reads an APK and each bundle's signed patch list. Doesn't load patch code. |
| `PreparedInspection(request)` | Same as `inspect`, but keeps the opened APK and bundles for one `patch` call. |
| `patch(PatchRequest, onEvent)` | Runs the patches and writes the signed output. Progress arrives as `RunEvent`s, including `PhaseStarted` as each phase begins. The outcome's `record` says what the build was made from. |
| `plan(PlanRequest)` | What a selection would run for an app, from patch metadata alone: each patch's compatibility, presets, whether it runs and why not, what requires it, and its option problems. Selection entries that name no patch are listed in `unknown` instead of failing, and options set on patches the plan does not run are ignored. |
| `changes(ChangesRequest)` | Compares a build's `record` with the patches available now: patches that changed, were added, or would be dropped. Empty when patching again would make the same build. |
| `versions(VersionsRequest)` | The versions of an app its patches are for, with how many patches take each and from which bundles. The first is the one to recommend: the version most patches of `preferredBundles` (the bundles the app is patched with) take, then the one most patches take, then the newest. Any version comes last. |
| `compareAppVersions(a, b)` | Positive when `a` came out after `b`, negative when before, zero when they are the same or nothing tells. Compares version codes when both are known, since names need not grow with releases, otherwise the numbers a name starts with, so `357.17 - Stable` reads as 357.17. |
| `parseOption(option, text)`, `optionText(value)` | Read option text as users type it (one list item per line) and print a value back the same way. Problems are typed `OptionProblem`s. |
| `ApkInspection(apkPath, splitPaths)` | Opens an APK, APKM, XAPK, or APKS and exposes its metadata, component files, and icon. |
| `abiNamed(name)`, `abiName(abi)` | Read and write the ABI names Android uses, such as the entries of a device's `Build.SUPPORTED_ABIS`, for `PatchRequest.deviceAbis`. |
| `dexMetadata(apkPath, sdk)` | Builds the `.dm` file to install next to a base APK, so Android compiles the app with its baseline profile at install. Null when there is nothing to compile from. On Android, `PackageInstaller.Session.writeApks(apks)` writes each APK with its `.dm` into an install session. |
| `writeSplitArchive(apkPaths, destination)` | Packs split APKs into one APKS file, as `PatchOutput.SplitArchive` writes them. |
| `importPkcs12`, `exportPkcs12`, `certificateFingerprint` | Read and write PKCS#12 key backups, the one format every Reseam app backs up and restores signing keys in. |
| `decodeReleaseIndex(json)`, `latestRelease(index, channel)` | Read a published `patches.json` or `manager.json`. |
| `mountQueryScript`, `installedApp`, `mountScript`, `unmountScript`, `mountStatusScript`, `isMounted`, `originalApkScript`, `installScript` | Mount a patched build over an installed app on a rooted device. The SDK writes the root scripts and reads their output; the host runs them in a root shell (`su --mount-master -c sh`), on the device or over adb. |
| `encodeSelection`, `encodePatchMetadata`, `encodeBuildRecord` | Store a selection, patch list, or build record as JSON, with matching `decode` functions. |

- **Trust.** A request lists the bundle signers it accepts in `trust.keys`. The SDK trusts no one on its own. `inspect` reads bundles from any signer and marks each one `trusted` or not; `patch` refuses untrusted ones.
- **Mount builds.** `installMethod = MOUNT` builds output to mount over the installed app. A patch that edits the manifest, or native code of an app that loads the native libraries it extracted at install, finishes `Unmountable`, and the run undoes it as it undoes a patch that fails: the output is what the run would have made without it. A patch that rewrites the written APK (`afterWrite`) is `Unmountable` before it runs. When undoing reaches patches already reported finished, the SDK sends `RunEvent.PatchesReverted` with them, and they run again.
- **Builds for one device.** `deviceAbis` lists a device's ABIs, most preferred first. The output then keeps only the native libraries that device loads, and from split input only its ABI split. The outcome's `nativeAbi` names the ABI it kept. Leave it empty for an APK to share.
- **Profiles.** A bundle's settings host, a hidden patch, lists the starting values it declares for an app in its `profiles`. Put the chosen key in the selection's `profiles` under the bundle's name, and the patched app starts with those settings. A key the bundle does not declare for the app fails `plan` and `patch`. Offer the profiles of a host only while `plan` says it runs, since a host that is left out writes no settings. Every bundle also takes the key `everythingOnProfile()` gives (`EVERYTHING_ON_PROFILE` in the browser package), which starts each toggle switched on. No catalog lists it, so offer it yourself, with your own text.
- **Failed patches.** By default a patch that fails fails the run with `PatchesFailed`. With `leaveOutFailed`, the SDK writes the output anyway: the run undoes each failed patch and leaves out the patches that need it, so the output is what it would have made had they not been selected. Their results say why.
- **Bundle files.** The SDK unpacks each bundle it loads into `reseam/bundles` in the cache directory, which on Android is the app's own. Later runs check those files and load them without unpacking again. Unpacking a bundle removes the files of bundles unused for a week.
- **Errors.** Failures are `SdkError` with a typed `Problem`, such as `UntrustedBundle`, `EngineTooOld`, or `PatchesFailed`.
- **Threads.** Calls are synchronous; run them off the main thread. `onEvent` runs on the calling thread and must not call back into the SDK.
- **Lifetimes.** `ApkInspection` component paths are valid until it is closed. A `PreparedInspection` needs the same input paths, in the same order, when you call `patch`, and the inputs must not change before then. `patch` consumes it, even on failure.

Android apps must install a class loader that can see the SDK and patch classes before loading bundles:

```kotlin
ReseamAndroidHost.setClassLoader(classLoader)
```

To let patches ask through `PatchRuntime.device` which apps are installed, they also install an implementation of `app.reseam.patch.Device`. Without one, patches see no device:

```kotlin
ReseamAndroidHost.setDevice(device)
```

Desktop apps need nothing: the engine attaches to the JVM it was loaded into, and patches see no device.

A patched app opens none of its web links on Android 12 and later until the user approves them, since it isn't verified for them. `context.appLinks(packageName)` says which domains it declares, which open in it and which it is verified for (null before Android 12), and `AppLinks.settings` is the page where the user picks them. With root, `appLinksScript(packageName, replacing)` turns them all on, first turning off the links of `replacing`, an installed original whose verified links would keep them.

How the BoltFFI bindings are set up is in [`docs/internals/boltffi.md`](../docs/internals/boltffi.md).

## Build

Install the release Rust targets:

```bash
rustup target add \
  aarch64-linux-android \
  armv7-linux-androideabi \
  x86_64-linux-android \
  i686-linux-android \
  x86_64-pc-windows-gnullvm
```

Set the Android NDK toolchain on `PATH`. Adjust the NDK version if needed:

```bash
export ANDROID_NDK_BIN="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export PATH="$ANDROID_NDK_BIN:$PATH"
```

Desktop releases support Linux x86-64 and Windows x86-64. On the Linux release
builder, put llvm-mingw's `bin` directory on `PATH` and extract a Windows Temurin
JDK. The target JDK supplies headers; it is never executed on Linux. Keep the
Linux JDK in `JAVA_HOME`:

```bash
export JAVA_HOME=/usr/lib/jvm/java-21-temurin-jdk
export JAVA_HOME_x86_64_pc_windows_gnullvm=/path/to/windows-jdk
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export AR_x86_64_pc_windows_gnullvm=llvm-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
cargo xtask regen patch-api
cargo xtask regen sdk
cargo xtask runtime
cargo xtask pack-sdk
```

JNI header selection uses `JAVA_HOME_<target>` first, then
`JAVA_HOME_<target_with_underscores>` (hyphens and dots replaced by underscores),
then `JAVA_HOME`. An explicit path must contain `include/jni.h` and the target's
`include/linux/jni_md.h`, `include/win32/jni_md.h`, or `include/darwin/jni_md.h`.
An invalid override fails instead of falling back to host headers. Native host
builds still need only `JAVA_HOME`; Android uses the NDK's headers.

`regen sdk` generates sources only. `pack-sdk` uses the pinned BoltFFI packager
for the four Android ABIs and source generation, then Cargo and the target C
compilers for Linux x86-64 and Windows x86-64 in sequence. xtask owns desktop
linking because BoltFFI 0.31 rejects Linux-to-Windows JVM packaging. System
libraries come from Rust's `native-static-libs` output; JNI headers use the same
target JDK selection as the patch bridge.
Outputs are build products, not sources:

- `sdk/generated/`: Kotlin and JNI sources
- `sdk/jniLibs/<abi>/libreseam-sdk-native.so`: the four Android ABIs
- `sdk/dist/android/desktopJniLibs/linux-x86_64/libreseam_sdk_native_jni.so`
- `sdk/dist/android/desktopJniLibs/windows-x86_64/reseam_sdk_native_jni.dll`

The JVM artifact carries both desktop libraries under `native/<platform>/`.
Generated bindings select the library by runtime OS and architecture and extract
it into the JVM's temporary directory before loading it. No `java.library.path`
setup is needed. Desktop hosts need a 64-bit JVM, Java 17 or newer. The Windows target configuration statically links the llvm-mingw runtime, so hosts do not need `libunwind.dll` or a compiler installation. Other desktop
platforms are not shipped in the release. Gradle refuses to package a JVM artifact
if either release library is missing.

## Publishing

The Kotlin packages are built by the Gradle project at the workspace root:

```bash
./gradlew publishToMavenLocal -PreseamSdkVersion=<version>
```

- `app.reseam:reseam-sdk` for apps that patch, such as Reseam Manager (Kotlin Multiplatform, Android and JVM)
- `app.reseam:reseam-patch-sdk` for patch authors

`reseam-sdk` depends on `reseam-patch-sdk`. Bundles then resolve the host's copy of the patch runtime, whose native calls reach the SDK library the host already loaded.

CI publishes both to the Reseam Maven registry on every `v*` tag, with the version taken from the tag.
