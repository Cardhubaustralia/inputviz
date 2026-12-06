#!/usr/bin/env bash
# Fails if our source code mentions Win32 APIs that anti-cheat software flags,
# or that would let inputviz touch other processes. See docs/SAFETY.md.
# Scans our own code only (crates/ and web/), not dependencies or docs.
set -euo pipefail
cd "$(dirname "$0")/.."

patterns=(
  'SetWindowsHookEx'      # low-level keyboard/mouse hooks
  'CallNextHookEx'
  'CreateRemoteThread'    # injection
  'WriteProcessMemory'
  'ReadProcessMemory'
  'VirtualAllocEx'
  'OpenProcess'           # touching other processes
  'CreateToolhelp32Snapshot'
  'EnumProcesses'
  'Process32First'
  'Module32First'
  'SendInput'             # input injection
  'keybd_event'
  'mouse_event'
  'IDXGISwapChain'        # graphics hooks
  'Direct3DCreate'
  'D3D11CreateDevice'
  'wglSwapBuffers'
  'vkQueuePresent'
)

regex=$(IFS='|'; echo "${patterns[*]}")
if grep -rnE --include='*.rs' --include='*.toml' --include='*.js' --include='*.ts' \
     --exclude-dir=node_modules --exclude-dir=target "$regex" crates web; then
  echo
  echo "ERROR: forbidden API referenced (see docs/SAFETY.md). inputviz must not use these."
  exit 1
fi
echo "OK: no forbidden APIs referenced."
