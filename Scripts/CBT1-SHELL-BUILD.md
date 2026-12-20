
# CBT1 Shell build (isolated AORUS lane)

Run on AORUS-DESKTOP in PowerShell. Choose a new direct child of the D: validation root:

~~~powershell
$dest = Join-Path 'A:\ShadowPlay-NEXT\Production\Build\Build-Validation' ('CBT1-Shell-' + [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss',[Globalization.CultureInfo]::InvariantCulture))
.\Scripts\build-dev.ps1 -Module Shell -Dest $dest
~~~

This lane compiles the x64 Launcher body/bootstrap, native OSC, managed Container and Web Helper. It snapshots their source plus the shared code and OSC frame-bridge header on D:. Its CEF 73 SDK and Visual Studio toolchain are existing local inputs. Managed restores use only locally cached packages copied into the isolated feed. The lane performs Launcher/UI payload parity and offline tests after compilation.

Outputs: Shell-Build-Manifest.json, Artifacts\, and Logs\ in the selected D: directory. These are compile artifacts, not a launchable full product. The lane builds no Capture worker and does not install, launch, record, or modify the CBT1 runtime. The nested SourceSnapshot Build-DEV layout exists for offline parity tests only.

Full and Capture lanes require active Capture/FFmpeg inputs. The archived PROJECT\Close Project\ tree is not a fallback. A missing active Capture input stops those lanes before restore or stage. Do not redirect the missing-owner check to the archive.

