"""Example: Calling batteryhub_ffi.dll from Python (ctypes)."""
import ctypes
import json
from pathlib import Path

DLL_PATH = Path(__file__).resolve().parent.parent / "batteryhub_ffi.dll"
lib = ctypes.CDLL(str(DLL_PATH))

lib.batteryhub_version.restype = ctypes.c_char_p
lib.batteryhub_poll_json.restype = ctypes.c_void_p
lib.batteryhub_free_string.argtypes = [ctypes.c_void_p]
lib.batteryhub_shutdown.restype = None

print("BatteryHub-RS FFI version:", lib.batteryhub_version().decode("utf-8"))

ptr = lib.batteryhub_poll_json()
try:
    raw = ctypes.cast(ptr, ctypes.c_char_p).value.decode("utf-8")
    snapshot = json.loads(raw)
    print(f"Updated: {snapshot['updated']} | Devices: {len(snapshot['devices'])}")
    for d in snapshot["devices"]:
        print(f"  - {d['name']} ({d['kind']}): {d['percent']}% (charging={d['charging']})")
finally:
    lib.batteryhub_free_string(ptr)
    lib.batteryhub_shutdown()
