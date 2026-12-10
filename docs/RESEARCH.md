# RESEARCH (facts with sources; confirmed 2026-12-08)
Raw evidence: ~/research/somnium-sdk/sources/ (C:\Users\Ymii\research\somnium-sdk\sources)

## R1. Somnium SDK distribution (PRIMARY, verified)
- Official doc https://somniumspace.com/en/documentation/getting-started/download-install (SPA; read via built-in browser get_page_text):
  - Required Unity: **6000.3.28f1** (Unity Hub install via https://unity.com/de/releases/editor/whats-new/6000.3.28f1).
  - SDK is "a project file that includes everything you need to upload avatars, wearables and worlds" -> ONE common Unity project ZIP for all types (so project types Avatar/World/Wearable = user-set tag, not separate templates).
  - ZIP URL: https://imprt.somnium.space/SDK/Current/SomniumSpaceSDK.zip ; official flow = extract, then Hub "Add project from disk".
- HTTP HEAD 2026-12-08: 200, Content-Length 349,974,140 (~334 MiB), Last-Modified Tue 24 Nov 2026 08:16:41 GMT, ETag "15308d22ec7bdd1:0", Accept-Ranges: bytes (resume + remote zip listing via Range works), IIS server. No checksum/signature header.
- ZIP central directory read via HTTP Range (no full download): 1466 entries, 375 MB uncompressed, single top folder `SomniumSpaceSDK_3.2.1/` => **SDK version 3.2.1 is derivable from the top-level folder name**. Contents: Assets/, Packages/{manifest.json,packages-lock.json}, ProjectSettings/ (ProjectVersion.txt = 6000.3.28f1 rev 8f082d2fe476), *.csproj at root, Assets/SomniumSpaceTemplates/{ItemsTemplate,SimpleWorldTemplate,WorldTemplate}, Assets/Plugins/{Meshia,UnityGLTF}. Bundled third-party licenses present (Meshia, UnityGLTF, TMP fonts).
- manifest.json: only Unity registry packages (URP 17.3.0, XRI 3.3.2, OpenXR 1.16.1, FBX exporter 5.1.6, ...); NO scopedRegistries, NO Somnium UPM package. => SDK is NOT UPM; treat as "official project ZIP" + separate UPM layer (matches brief section 11).
- Update detection design: no version API found yet -> use ETag/Last-Modified/Content-Length + zip top-folder name (3.2.1). Never invent versions.
- Open: ToS/redistribution terms (doc pages /terms?, /privacy via ?modal=terms_of_service) not yet read; optional-plug-ins page not yet read; whether an older-versions list exists.

## TODO research (next)
Unity Hub CLI v3 vs v4, Unity CLI (docs.unity.com/en-us/unity-cli), UPM manifest/scoped registry/registry HTTP API, OpenUPM API, vrc-get/ALCOM source (MIT? check LICENSE), Somnium ToS.

## R2. Optional plug-ins page (PRIMARY, read 2026-12-08)
https://somniumspace.com/en/documentation/getting-started/optional-plug-ins
- Optional (paid Asset Store, user buys): Dynamic Bones (assetstore 16743), Magica Cloth 2 (242307). Worlds: XR Interaction Toolkit "manually install version 3.0.5" via Package Manager "Add package by name".
- **Discrepancy**: doc says XRI 3.0.5 but SDK 3.2.1 manifest pins com.unity.xr.interaction.toolkit 3.3.2 -> treat docs as possibly stale; SDK project manifest is the stronger evidence; surface as a compatibility note, don't auto-change.
- Asset-Store assets cannot be installed by UPM registry: app can only link out.

## R3. Somnium Terms of Service (PRIMARY; https://somniumspace.com/en/documentation/getting-started/download-install?modal=terms_of_service, read 2026-12-08)
- §7.1: Platform may be accessed only via the official client, official SDK, or expressly authorized interfaces; no unofficial "client, launcher, or application". => **Our app must never talk to Somnium Platform/account/upload APIs, never log in, never automate uploads.** It only manages local Unity projects and downloads the public SDK ZIP.
- §7.2: no modifying/replacing official client or assets; no reverse engineering of the Platform. => app must not patch SDK internals for platform behaviour.
- §4.9: SDK personal-use uploads free. §6.1: SDK/scripting use must not be malicious.
- No explicit SDK redistribution/modification grant found in ToS => **Decision: never bundle or re-host the SDK; always download from the official URL**; "repair/update" works on the user's local copy with backups.
- Not found: separate SDK license file inside zip root (only third-party Plugins licenses). Treat as UNVERIFIED; recommend asking Somnium (keymaster@somniumspace.com) before any redistribution.

## R4. Unity Hub / Unity CLI (subagent report, accessed 2026-12-08; subagent claims, spot-verify before relying)
- Hub 3 CLI = `"<Unity Hub.exe>" -- --headless <cmd>`: editors (-r releases, -i installed, -a both), install-path (-g/-s), install (--version --changeset --module --childModules), install-modules. https://docs.unity.com/en-us/hub/use-hub-cli , https://docs.unity.com/en-us/hub/hub-cli-reference
- **Hub CLI deprecated from Hub 3.18.0; Hub 4+ refuses Hub CLI commands and points to Unity CLI** (editors/install-path/install/install-modules map 1:1 to `unity ...`). https://docs.unity.com/en-us/hub/hub-cli
- Unity CLI: Hub 4 installs it automatically; also `winget install Unity.CLI`, `curl -fsSL https://unity.com/install.sh | bash` (mac/linux); `UNITY_CLI_HOME`. Commands: `unity install [ver] [-c changeset] [-m module] [--cm]`, `install-modules --editor-version`, `uninstall`, `editors [-r -i --json]`, `editors add <path>`, `install-path`, `modules list <ver>`, `open <path>`, `projects`, `status`, `wait ready --project-path`. `unity <cmd> --help` is authoritative. https://docs.unity.com/en-us/unity-cli/use-unity-cli , .../unity-cli/reference/editor-project-commands
- Default Editor dir Windows `C:\Program Files\Unity\Hub\Editor` (matches this PC); Hub data `%APPDATA%\UnityHub`. https://docs.unity.com/hub/install-hub-win-mac
- UNVERIFIED: Windows CLI default path, `editors-v2.json`/`secondaryInstallPath.json` formats (ALCOM source reads them: see R6). => design: Hub/CLI adapter with 3 detection modes (ReadConfig / CLI / Hub-headless) + disk scan + manual add. This PC: Unity Hub.exe not found at standard path -> detection must not assume it.

## R5. UPM (subagent report + own probes)
- manifest.json keys: dependencies, enableLockFile, resolutionStrategy, scopedRegistries[{name,url,scopes}], testables, pinnedPackages; all optional; unknown keys must be preserved. https://docs.unity.com/en-us/engine/current/manual/packages-list/managing-packages-manifest/upm-manifest-prj
- Scoped registries: scopes are exact names/namespaces (no wildcards); Unity needs registry to implement /-/v1/search or /-/all to show it in My Registries. https://docs.unity.com/en-us/engine/current/manual/packages-list/upm-scoped/use
- Auth: ~/.upmconfig.toml `[npmAuth."<url>"] token=`/`_auth=` (+alwaysAuth). https://docs.unity.com/en-us/engine/6000.6/manual/packages-list/upm-config/files
- Git URL: `...git?path=/sub#<tag|branch|full-sha>` (path before #rev), git+ prefix rules. https://docs.unity.com/en-us/engine/current/manual/packages-list/upm-git-dependencies/upm-git
- packages-lock.json = resolver output, don't hand-edit.
- Client API: Add/AddAndRemove/List/Remove/Resolve/Search/SearchAll/Embed/Pack; sequential calls only; Search queries only the main Unity registry. batch: -batchmode -quit -projectPath -executeMethod (static, Editor folder), -nographics, -logFile; cannot open same project in batch while Editor has it open. https://docs.unity.com/en-us/engine/current/script-reference/unityeditor/packagemanager/client , .../command-line-arguments/editor
- **Own probe 2026-12-08 (curl):** packages.unity.com: `GET /<name>` packument = 200 JSON (e.g. com.unity.xr.management, 125 KB, has 4.6.1); `/-/v1/search` and `/-/all` = **404**. package.openupm.com: `/-/v1/search?text=vrm&size=2` = 200 JSON; `/-/all` = 200 (3.1 MB).
  => Direct search works for OpenUPM / npm-style scoped registries; **Unity registry has no public search endpoint**: browse = known-name packument lookup + curated/derived list (e.g. packages in Editor's built-in manifest / Client.SearchAll through the project's Editor). Must be labelled honestly in UI ("search limited").
- UNVERIFIED: lockfile exact name case (ALCOM uses `Temp/UnityLockfile`, see R6).

## R6. ALCOM / vrc-get (subagent report; repo https://github.com/vrc-get/vrc-get master @696b80f, accessed 2026-12-08)
- **License: root LICENSE = MPL-2.0** (Cargo workspace + SPDX headers agree); vrc-get-gui/README says MIT (conflict; treat MPL-2.0). Third-party: icon CC BY 4.0, fonts Anton/Noto Sans OFL. Locale files have no header (UNVERIFIED).
- **Decision: write original code, use ALCOM only as design reference (ideas not restricted). If any file is ever copied, keep MPL notices and publish modified files under MPL-2.0. Do not reuse ALCOM icon/branding.**
- Stack: Tauri 2 (=2.12.7), React 19 + Vite + TS, TanStack Router/Query, shadcn-style Radix UI + Tailwind v4, react-toastify, i18next (9 locales, json5), tauri-specta typed IPC, Biome. Project DB: sqlite (rusqlite) + VCC liteDb sync (VCC part is VRChat-specific: skip).
- Reusable ideas (paths under vrc-get-gui/src unless noted): Hub detection `vrc-get-vpm/src/unity_hub/find_unity_from_unity_hub_logic.rs` (editors-v2.json, secondaryInstallPath.json, disk scan, dedupe), `unity_hub.rs` (headless editors -i), `unity_cli.rs`; launch `commands/project.rs project_open_unity` (refuse if Temp/UnityLockfile locked, noexec check, spawn `-projectPath`), `unity_process.rs` (sysinfo, match Unity process by cwd); backup `utils.rs collect_notable_project_files_tree` (skip Logs/obj/Temp, symlinks, .git, Library except LastSceneManagerSetup.txt) + `compressor.rs` parallel zip with progress; async IPC `commands/async_command.rs` + `lib/call-async-command.ts` (<channel>:progress/finished/cancel); download cache `package_installer.rs` (stream+SHA-256, ETag refetch); i18n layout `lib/i18n.ts`, `locales/*.json5`.
- VPM-specific, do NOT port: vrc-get-vpm crate, packages.vrchat.com URLs, vcc.liteDb/vcc://, repositories.alcomrepositories, VRChat templates, exclude_vpm backup logic.

## Gaps / to verify in implementation
Unity CLI Windows detection recipe; editors-v2.json real format on this machine (inspect %APPDATA%\UnityHub if present); Temp/UnityLockfile name; Client.SearchAll signature; SDK license inside zip.

## R7. Real-machine probe: Unity CLI on this PC (2026-12-08, read-only commands)
- `%APPDATA%\UnityHub\cli-install.json` => {"path":"C:\Users\Ymii\AppData\Local\Unity\bin\unity.exe","version":"1.0.1","layout":"windows"} (Hub-written pointer to the CLI; good discovery source). No editors-v2.json / secondaryInstallPath.json on this Hub 4-style install (projects-v1.json present, empty).
- `unity --version` -> `1.0.1`. `unity install-path` -> TSV `key\tvalue` / `path\tC:\Program Files\Unity\Hub\Editor`.
- `unity editors --json` -> `{"success":true,"command":"editors","data":{"items":[{version,alias,architecture,default,location?,modules?,moduleNames?,upgradeTo?}],"total":7,"nextPage":null,"partial":false},"errors":[],"warnings":[],"notifications":[{code:"CLI_UPDATE_AVAILABLE",...}]}`. Items WITHOUT `location` are installable releases; WITH `location` are installed (6000.3.5f2, 2022.3.22f1 here). Releases listed include 6000.3.30f1 but 6000.3.28f1 (SDK-required) not in this list => need `unity editors -r`/install attempt to learn availability; installing an older exact version may need changeset (`-c`). UNVERIFIED -> test when user approves install.
- Design consequence: primary discovery = Unity CLI JSON (parse defensively: ignore unknown fields), fallback = disk scan of install-path + Hub config files, + manual add. Unity CLI 1.3.0 is available (we do not auto-update it).

## R8. Unity CLI install (REAL run 2026-12-08)
`unity --format ndjson --verbose --non-interactive --no-pager install 6000.3.28f1 -c 8f082d2fe476 -y` -> ndjson lines: `{"type":"progress","pct":N,"msg":"...","phase":"download|install"}` then `{"type":"result","success":true,"data":{"completedUids":[...],"items":[{"uid","kind":"editor","status":"installed"}]},...}`; exit 0. Installed to C:\Program Files\Unity\Hub\Editor\6000.3.28f1 (no UAC problem; 4.2 GB). `--resume` only resumes paused downloads (no-op otherwise). `msg` is localized (ja) -> parse `type/pct/phase`, never text. Changeset came from SDK ProjectVersion.txt revision (8f082d2fe476) => app can derive it. `unity install X --dry-run` prints plan (downloadSize, checksum, alreadyInstalled) without installing.

## R9. SDK version identification inside a project (REAL, extracted SDK 3.2.1, 2026-12-08)
- No version file in the project. SDK marker: `Assets/Plugins/SomniumSpace/SomniumSpace.SDK.dll` (+ Bundles/Common/Helpers/User/Tools, Bridge/SomniumSpace.Bridge*.dll).
- PE FileVersion of DLLs: SDK/Common = 3.0.0.0, Bridge = 3.1.0.0 -> **does NOT equal the ZIP release (3.2.1)**. Unreliable as release id.
- D8: identify "is SDK project" by marker DLL; identify release via **SHA-256 fingerprint** of marker DLLs recorded in app DB when the app installs a release (fingerprint->release table); unknown fingerprints shown as "SDK detected, release unknown (assemblies 3.0.0/3.1.0)". Never write marker files into user projects.

## R10. Package-manager design inputs (2026-12-09)
Brief of 2026-12-09 asked for a VCC/ALCOM-grade UPM manager. ALCOM/vrc-get source was studied in R6 (MPL-2.0; ideas only, no code copied). Findings used here:
- **Lock file is the truth, manifest is the request** (own probes on real Unity 6000.3.28f1 projects, see TEST_RESULTS "UPM real"): after editing `Packages/manifest.json`, Unity (even headless) rewrites `packages-lock.json` with `version/depth/source/dependencies/url`. Sources seen: `registry`, `builtin` (editor-bundled incl. URP/ugui/test-framework), `git` (lock `version` = the full git specifier, plus `hash`), `local`, `local-tarball`, `embedded`. => a package is "installed" only when the lock agrees with the manifest; otherwise it is shown as "Waiting for Unity" (`pkgmgr::State::Pending`).
- **Unity batch mode resolves packages**: `Unity.exe -batchmode -nographics -quit -projectPath P -logFile L` re-resolves, downloads into Library/PackageCache and writes the lock; ~6-25 s for a small project, ~100 s for the full SDK project (real, 2026-12-09). Exit code 1 + log block `An error occurred while resolving packages:` + indented reason lines on failure. The licensing line `[Licensing::Module] Error: Access token is unavailable` appears on successful runs too and must not be treated as failure. Source: own runs; Unity manual https://docs.unity3d.com/ja/current/Manual/upm-manifestPrj.html and https://docs.unity3d.com/ja/current/Manual/upm-api.html (Client.Resolve is the editor-side equivalent; not needed from outside).
- **Registry APIs differ** (own curl probes 2026-12-09): `packages.unity.com` has NO `/-/all` and NO `/-/v1/search` (404); only `GET /<name>` packuments (versions, `unity`, `dependencies`, `keywords`, no author/changelog for most). `package.openupm.com` supports `GET /-/v1/search?text=` (npm search; has keywords). So Browse on the Unity registry is exact-name / `com.unity.<text>` lookup only; search-capable registries are detected by the endpoint, never assumed.
- **Git packages**: Unity accepts `https://host/o/r.git?path=/sub#rev`; a repo is installable only if package.json exists at that path/rev. For GitHub we verify via `raw.githubusercontent.com/<o>/<r>/<rev|HEAD>/<path>/package.json` (real check against mob-sakai/ParticleEffectForUGUI = ok, torvalds/linux = 404 => refused). Other hosts cannot be verified without running git; the user must type the package name and the entry is flagged unverified.
- **Do not write PackageCache or the lock**: reinstall is implemented as remove -> Unity resolve -> add -> Unity resolve, never by deleting `Library/PackageCache` entries.
- **Somnium SDK required packages**: the official SDK template's `Packages/manifest.json` (SDK 3.2.1, Unity 6000.3.28f1) lists the direct dependencies in `pkgmgr::SDK_REQUIRED`; removing one asks for an explicit acknowledgement.

## R11. Asset Store plug-ins: ownership and import (2026-12-10)
- No official, documented way to list an account's purchased Asset Store packages from outside the Editor was found (web search 2026-12-10: https://discussions.unity.com/t/how-can-i-get-a-list-of-all-my-assets-from-the-asset-store/945088 and unofficial publisher-panel wrappers only). Reading it would also need the account token, which this app never handles.
- Unity caches downloads in `%APPDATA%\Unity\Asset Store-5.x\<publisher>\<category>\` (https://docs.unity3d.com/2019.4/Documentation/Manual/AssetStorePackages.html; confirmed on this PC for Unity 6).
- Own probe of the two cached files: the gzip header extra field is `A$` + length + JSON with `id`, `version`, `title`, `publisher`. Dynamic Bone = 16743 (1.3.4, only `Assets/DynamicBone`), Magica Cloth 2 = 242307 (2.18.5, only `Assets/MagicaCloth2`).
- `https://assetstore.unity.com/packages/slug/<id>` redirects to the product page (built-in browser; curl gets 404).
- Decision: "owned" = a download with that id exists. Otherwise open the store page and let the user pick a file by hand (covers a moved cache).
- Own probe (Unity 6000.3.28f1, Unity Hub 4.0.2 MSIX running and signed in): batch mode is not signed in (`UnityConnect.loggedIn` false after 40 s), a visible Editor is (true after 2 s). Inside it, the internal `IAssetStoreRestAPI.GetPurchases` returns the account's purchases; both supported assets matched by `productId`. No token is read by our script. This replaces "no way to ask" above for the in-Editor case; internal API, so it may break with another Unity version.
