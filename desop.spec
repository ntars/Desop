# -*- mode: python ; coding: utf-8 -*-

import os
from PySide6 import QtPluginPaths

# Collect PySide6 platform plugins explicitly (D4.1)
pnp = QtPluginPaths()
plugin_dirs = pnp.pluginDirectories()

# Find the platform plugin directory (contains qwindows.dll / libqwindows.dylib)
platform_plugin_dir = None
for d in plugin_dirs:
    if os.path.isdir(os.path.join(d, "platforms")):
        platform_plugin_dir = os.path.join(d, "platforms")
        break

binaries = []
datas = []

if platform_plugin_dir:
    binaries += [(os.path.join(platform_plugin_dir, f), "platforms") for f in os.listdir(platform_plugin_dir) if f.startswith("libqwindows") or f.startswith("qwindows")]

a = Analysis(
    ['desop/__main__.py'],
    pathex=[],
    binaries=binaries,
    datas=datas,
    hiddenimports=['PySide6.QtCore', 'PySide6.QtGui', 'PySide6.QtWidgets'],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=['tkinter', 'test', 'unittest'],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name='desop',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
app = BUNDLE(
    exe,
    name='desop.app',
    icon=None,
    bundle_identifier=None,
)
