# Builds and runs the audio core tests with the Microsoft C++ compiler.
$ErrorActionPreference = 'Stop'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$env:PATH += ';' + (Split-Path $vswhere)
$out = Join-Path $env:TEMP 'tunnel-core-test'
New-Item -ItemType Directory -Force $out | Out-Null
$test = Join-Path $PSScriptRoot 'core_test.cpp'
$live = Join-Path $PSScriptRoot 'live.cpp'
$core = Join-Path $PSScriptRoot '..\ios\core\TunnelCore.cpp'
cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && cl /nologo /std:c++20 /EHsc /O2 /W4 /D_CRT_SECURE_NO_WARNINGS /DNOMINMAX /Fo:$out\ /Fe:$out\test.exe `"$test`" `"$core`" && cl /nologo /std:c++20 /EHsc /O2 /W4 /DNOMINMAX /Fo:$out\ /Fe:$out\live.exe `"$live`" `"$core`" ws2_32.lib && $out\test.exe"
exit $LASTEXITCODE
