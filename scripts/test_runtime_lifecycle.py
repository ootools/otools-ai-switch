from __future__ import annotations

import ctypes
import ctypes.wintypes
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

HOST_TASK = r'''
import ctypes
import ctypes.wintypes
import json
import os
import pathlib
import sys

library = pathlib.Path(sys.argv[1]).resolve()
if os.name != "nt":
    raise RuntimeError("explicit DLL unload is only verified on Windows")
if not library.is_file():
    raise RuntimeError(f"test library does not exist: {library}")
if not os.environ.get("OTOOLS_AI_SWITCH_DATA_DIR"):
    raise RuntimeError("OTOOLS_AI_SWITCH_DATA_DIR must be set for every child")

dll = ctypes.WinDLL(str(library))
handle = dll._handle
invoke = dll.otools_plugin_invoke
invoke.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
invoke.restype = ctypes.c_void_p
free = dll.otools_plugin_free
free.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
free.restype = None

def call(method, payload=None):
    encoded = json.dumps({"method": method, "payload": payload or {}}).encode("utf-8")
    input_buffer = ctypes.create_string_buffer(encoded)
    output_len = ctypes.c_size_t()
    output_ptr = invoke(input_buffer, len(encoded), ctypes.byref(output_len))
    if not output_ptr:
        raise RuntimeError(f"{method}: native response pointer was null")
    try:
        response = json.loads(ctypes.string_at(output_ptr, output_len.value))
    finally:
        free(output_ptr, output_len.value)
    if not response.get("ok"):
        raise RuntimeError(f"{method}: {response.get('error')}")
    return response

try:
    # These cross the real host/native boundary; do not replace with direct Rust calls.
    call("get_settings")
    call("subscribe_route_proxy_live_log", {"platform": "codex"})
    call("unsubscribe_route_proxy_live_log")
    call("__otools_shutdown__")
except BaseException:
    # A failed shutdown must not be reported as a successful unload.
    raise
else:
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    free_library = kernel32.FreeLibrary
    free_library.argtypes = [ctypes.wintypes.HMODULE]
    free_library.restype = ctypes.wintypes.BOOL
    invoke = None
    free = None
    if not free_library(handle):
        raise ctypes.WinError(ctypes.get_last_error())
    # Prevent ctypes' DLL finalizer from trying to unload the same handle again.
    dll._handle = 0
    get_module_handle = kernel32.GetModuleHandleW
    get_module_handle.argtypes = [ctypes.wintypes.LPCWSTR]
    get_module_handle.restype = ctypes.wintypes.HMODULE
    if get_module_handle(str(library)):
        raise RuntimeError("native DLL is still loaded after FreeLibrary")
    # No function pointer or DLL object is accessed after this point.
    print(json.dumps({"shutdown": True, "unloaded": True}))
'''


def run_child(library: Path, data_dir: Path) -> dict:
    env = {
        **os.environ,
        "OTOOLS_AI_SWITCH_TEST_LIBRARY": str(library),
        "OTOOLS_AI_SWITCH_DATA_DIR": str(data_dir),
    }
    result = subprocess.run(
        [sys.executable, "-I", "-c", HOST_TASK, str(library)],
        capture_output=True,
        text=True,
        env=env,
        timeout=30,
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"lifecycle child failed with exit code {result.returncode}:\n"
            f"stdout={result.stdout}\nstderr={result.stderr}"
        )
    try:
        state = json.loads(result.stdout.strip())
    except json.JSONDecodeError as error:
        raise RuntimeError(f"lifecycle child returned invalid JSON: {result.stdout!r}") from error
    if state != {"shutdown": True, "unloaded": True}:
        raise RuntimeError(f"unexpected lifecycle result: {state!r}")
    return state


def main() -> int:
    if os.name != "nt":
        raise RuntimeError("test_runtime_lifecycle.py requires Windows for explicit DLL unload")
    raw_library = os.environ.get("OTOOLS_AI_SWITCH_TEST_LIBRARY")
    if not raw_library:
        raise RuntimeError("OTOOLS_AI_SWITCH_TEST_LIBRARY must point to the freshly built native DLL")
    library = Path(raw_library).resolve()
    if not library.is_file():
        raise RuntimeError(f"test library does not exist: {library}")
    if library.name.lower() != "otools_ai_switch_native.dll":
        raise RuntimeError(f"refusing unexpected test library: {library.name}")

    results = []
    # Two independent child processes model repeated host load/shutdown cycles.
    for _ in range(2):
        with tempfile.TemporaryDirectory(prefix="otools-ai-switch-runtime-") as directory:
            data_dir = Path(directory).resolve()
            results.append(run_child(library, data_dir))
    print(json.dumps({"cycles": len(results), "library": str(library)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
