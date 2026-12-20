
# CBT1 Build Layout

One project root. Keep inputs, executable builds, and references separate.

| Role | Path from Production root | Contract |
|---|---|---|
| Project source | PROJECT | Inputs only. Compile by owner. Close Project is archive, never an implicit build input. |
| DEV configuration | Build/Build-DEV/Config-Build/Build-DEV | One active map: build-paths.json, with dev-layout.json, version.json, .Build marker and stamp inputs nearby. |
| DEV CBT1 runtime | Build/Build-DEV/ShadowPlay NEXT [CBT1] | Existing working area. Not a temporary output or restore source. Preserve staged-install guards. |
| Test output | Build/Build-DEV/TEST-Build | Local test role; heavy compile snapshots remain isolated on A:\ShadowPlay-NEXT\Production\Build\Build-Validation. |
| Layout Preview | Build/Build-DEV/Config-Build/Build-DEV/Layout-Preview | Reference only. Never use it to supply a missing DLL, start a runtime, or claim release parity. |
| Product destination | Build/Build-Product/CBT1 | Release role only. Empty or placeholder means not published. |
| Product config reservation | Build/Build-Product/Config Build/Build-Product | Reserved; not an input for a DEV compile. |
| Historical config | Build/Build-DEV/Config-Build/Build-DEV/Null | Read-only evidence, not active config. |

Check the map without running restore, build, deploy, or launching a process:
~~~powershell
.\Scripts\Test-CBT1Layout.ps1
~~~

Next, wire one path for each consumer: build-dev.ps1, Build-CBT1Shell.ps1, managed and native MSBuild imports, moved preflight/report scripts, and BuildTool. Do not create a second copy or junction under the old config location. Next Build acceptance should prove owner source → versioned artifact → explicit destination, without pulling Capture back from the archive.
