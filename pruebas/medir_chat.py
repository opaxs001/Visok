"""Windows: python pruebas/medir_chat.py visor-chat.exe exportacion.zip"""
import ctypes as ct
from ctypes import wintypes
import json
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import zipfile


def memoria(proceso):
    """Cuenta páginas residentes privadas y compartidas mediante QueryWorkingSet."""
    handle = wintypes.HANDLE(int(proceso._handle))
    query = ct.windll.psapi.QueryWorkingSet
    query.argtypes = [wintypes.HANDLE, ct.c_void_p, wintypes.DWORD]
    size = 32768
    while size <= 4_194_304:
        pages = (ct.c_size_t * size)()
        if query(handle, pages, ct.sizeof(pages)):
            break
        if ct.windll.kernel32.GetLastError() != 24:  # ERROR_BAD_LENGTH
            raise ct.WinError()
        size *= 2
    else:
        raise RuntimeError("No se pudo leer el conjunto de trabajo.")
    # El primer DWORD_PTR es el número de páginas. El bit 8 indica Shared.
    count = pages[0]
    private = sum(not (p & 0x100) for p in pages[1:count + 1])
    class Counters(ct.Structure):
        _fields_ = [("size", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ct.c_size_t) for name in (
                "peak_ws", "ws", "peak_paged", "paged", "peak_nonpaged", "nonpaged",
                "pagefile", "peak_pagefile", "private_commit"
            )
        ]
    counters = Counters()
    counters.size = ct.sizeof(counters)
    if not ct.windll.psapi.GetProcessMemoryInfo(handle, ct.byref(counters), counters.size):
        raise ct.WinError()
    import mmap
    return private * mmap.PAGESIZE / 2**20, count * mmap.PAGESIZE / 2**20, counters.private_commit / 2**20


def run(exe, data, temp):
    report = temp / "medicion.json"
    with subprocess.Popen([exe, data, "--measure", report]) as proc:
        try:
            ct.windll.user32.WaitForInputIdle(wintypes.HANDLE(int(proc._handle)), 15000)
            time.sleep(0.8)
            samples = []
            for _ in range(5):
                samples.append(memoria(proc))
                time.sleep(0.15)
            if proc.wait(timeout=90):
                raise RuntimeError("El visor terminó con un error.")
        finally:
            if proc.poll() is None:
                proc.terminate()
    result = json.loads(report.read_text(encoding="utf-8"))
    if "error" in result:
        raise RuntimeError(result["error"])
    result["private_resident_MiB"] = statistics.median(x[0] for x in samples)
    result["total_resident_MiB"] = statistics.median(x[1] for x in samples)
    result["private_commit_MiB"] = statistics.median(x[2] for x in samples)
    return result


if __name__ == "__main__":
    exe, source = (Path(arg).resolve() for arg in sys.argv[1:])
    with tempfile.TemporaryDirectory(prefix="visor-medicion-") as work:
        temp = Path(work)
        data = source
        if source.suffix.lower() == ".zip":
            with zipfile.ZipFile(source) as archive:
                files = [f for f in archive.namelist() if f.lower().endswith(".json")]
                if len(files) != 1:
                    raise ValueError("Indica el JSON de la exportación que quieres probar.")
                data = temp / "exportacion.json"
                with archive.open(files[0]) as src, data.open("wb") as dest:
                    shutil.copyfileobj(src, dest)
        print(json.dumps(run(exe, data, temp), indent=2))
