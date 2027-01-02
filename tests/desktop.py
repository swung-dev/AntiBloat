"""An invisible desktop, and what is needed to start Hyper-Suite there and look at it from outside.

Every desktop of Windows has windows of its own. So nothing here is ever seen, no key or click of
yours gets there, and nothing here reaches your windows. Settings and files of the program go to a
new folder below target\\tests, never to yours. Whatever is started here ends with the script.
"""
import ctypes
import ctypes.wintypes as w
import os
import shutil
import struct
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

user = ctypes.WinDLL("user32", use_last_error=True)
kernel = ctypes.WinDLL("kernel32", use_last_error=True)
gdi = ctypes.WinDLL("gdi32")
psapi = ctypes.WinDLL("psapi")
pointer = ctypes.c_void_p


class StartupInfo(ctypes.Structure):
    _fields_ = [("size", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR)] + [
        (name, w.DWORD) for name in ("x", "y", "width", "height", "columns", "rows", "fill", "flags")
    ] + [("show", w.WORD), ("more", w.WORD), ("reserved2", pointer), ("input", w.HANDLE), ("output", w.HANDLE), ("error", w.HANDLE)]


class ProcessInfo(ctypes.Structure):
    _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("id", w.DWORD), ("thread_id", w.DWORD)]


class Memory(ctypes.Structure):
    _fields_ = [("size", w.DWORD), ("faults", w.DWORD)] + [
        (name, ctypes.c_size_t)
        for name in ("most", "working", "a", "b", "c", "d", "paged", "most_paged", "private")
    ]


def declare(function, result, *arguments):
    function.restype, function.argtypes = result, arguments


declare(user.CreateDesktopW, w.HANDLE, w.LPCWSTR, pointer, pointer, w.DWORD, w.DWORD, pointer)
declare(user.SetThreadDesktop, w.BOOL, w.HANDLE)
declare(user.PostMessageW, w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
declare(user.SendMessageTimeoutW, w.LPARAM, w.HWND, w.UINT, w.WPARAM, w.LPARAM, w.UINT, w.UINT, pointer)
declare(user.GetWindowThreadProcessId, w.DWORD, w.HWND, pointer)
declare(user.GetWindowTextW, ctypes.c_int, w.HWND, w.LPWSTR, ctypes.c_int)
declare(user.GetClassNameW, ctypes.c_int, w.HWND, w.LPWSTR, ctypes.c_int)
declare(user.IsWindowVisible, w.BOOL, w.HWND)
declare(user.GetDC, w.HDC, w.HWND)
declare(user.ReleaseDC, ctypes.c_int, w.HWND, w.HDC)
declare(user.PrintWindow, w.BOOL, w.HWND, w.HDC, w.UINT)
declare(gdi.CreateCompatibleDC, w.HDC, w.HDC)
declare(gdi.CreateCompatibleBitmap, w.HBITMAP, w.HDC, ctypes.c_int, ctypes.c_int)
declare(gdi.SelectObject, pointer, pointer, pointer)
declare(gdi.GetDIBits, ctypes.c_int, w.HDC, w.HBITMAP, w.UINT, w.UINT, pointer, pointer, w.UINT)
declare(gdi.DeleteObject, w.BOOL, pointer)
declare(gdi.DeleteDC, w.BOOL, w.HDC)
declare(kernel.CreateJobObjectW, w.HANDLE, pointer, w.LPCWSTR)
declare(kernel.SetInformationJobObject, w.BOOL, w.HANDLE, ctypes.c_int, pointer, w.DWORD)
declare(kernel.AssignProcessToJobObject, w.BOOL, w.HANDLE, w.HANDLE)
declare(kernel.WaitForSingleObject, w.DWORD, w.HANDLE, w.DWORD)
declare(kernel.GetProcessTimes, w.BOOL, w.HANDLE, pointer, pointer, pointer, pointer)
declare(kernel.GetProcessHandleCount, w.BOOL, w.HANDLE, pointer)
declare(kernel.ResumeThread, w.DWORD, w.HANDLE)
declare(kernel.CloseHandle, w.BOOL, w.HANDLE)
declare(kernel.OpenMutexW, w.HANDLE, w.DWORD, w.BOOL, w.LPCWSTR)
declare(psapi.GetProcessMemoryInfo, w.BOOL, w.HANDLE, pointer, w.DWORD)

KEY_DOWN, CHARACTER, CLOSE = 0x100, 0x102, 0x10
TAB, ENTER, ESCAPE, SPACE = 0x09, 0x0D, 0x1B, 0x20
LEFT, UP, RIGHT, DOWN = 0x25, 0x26, 0x27, 0x28


def until(question, seconds):
    """The first answer that is not empty, or None when the time is up."""
    end = time.perf_counter() + seconds
    while True:
        answer = question()
        if answer or time.perf_counter() > end:
            return answer or None
        time.sleep(0.004)


def taken(mutex):
    """Another copy of a tool that exists only once runs on this PC."""
    handle = kernel.OpenMutexW(0x100000, False, mutex)
    if handle:
        kernel.CloseHandle(handle)
    return bool(handle)


class Program:
    """A process on the invisible desktop."""

    def __init__(self, desktop, info, began):
        self.desktop, self.id, self.handle, self.began = desktop, info.id, info.process, began

    def windows(self, kind=None):
        return [window for window, name, owner in self.desktop.windows() if owner == self.id and kind in (None, name)]

    def window(self, kind, seconds=15):
        """Its window as soon as it is seen and answers. `opened` is how long that took."""
        window = until(lambda: next((one for one in self.windows(kind) if answers(one)), None), seconds)
        self.opened = time.perf_counter() - self.began
        return window

    def ended(self, seconds=10):
        return kernel.WaitForSingleObject(self.handle, int(seconds * 1000)) == 0

    def processor_seconds(self):
        times = [w.FILETIME() for _ in range(4)]
        kernel.GetProcessTimes(self.handle, *[ctypes.byref(one) for one in times])
        return sum(one.dwHighDateTime << 32 | one.dwLowDateTime for one in times[2:]) / 1e7

    def memory(self):
        """Private memory and working set in MB."""
        counters = Memory()
        counters.size = ctypes.sizeof(counters)
        psapi.GetProcessMemoryInfo(self.handle, ctypes.byref(counters), counters.size)
        return counters.private / 1e6, counters.working / 1e6

    def handles(self):
        count = w.DWORD()
        kernel.GetProcessHandleCount(self.handle, ctypes.byref(count))
        return count.value


def answers(window, milliseconds=1500):
    """The window takes a message, so it does not hang."""
    result = ctypes.c_size_t()
    return bool(user.SendMessageTimeoutW(window, 0, 0, 0, 2, milliseconds, ctypes.byref(result)))


def press(window, *keys):
    for key in keys:
        user.PostMessageW(window, KEY_DOWN, key, 0)


def write(window, text):
    for character in text:
        user.PostMessageW(window, CHARACTER, ord(character), 0)


def close(window):
    user.PostMessageW(window, CLOSE, 0, 0)


def title(window):
    text = ctypes.create_unicode_buffer(300)
    user.GetWindowTextW(window, text, 300)
    return text.value


def picture(window):
    """Width, height and the bytes (blue, green, red, nothing) of what a window shows."""
    place = w.RECT()
    user.GetWindowRect(w.HWND(window), ctypes.byref(place))
    wide, high = place.right - place.left, place.bottom - place.top
    screen = user.GetDC(None)
    canvas = gdi.CreateCompatibleDC(screen)
    bitmap = gdi.CreateCompatibleBitmap(screen, wide, high)
    before = gdi.SelectObject(canvas, bitmap)
    user.PrintWindow(window, canvas, 2)
    head = struct.pack("<IiiHHIIiiII", 40, wide, -high, 1, 32, 0, 0, 0, 0, 0, 0)
    data = ctypes.create_string_buffer(wide * high * 4)
    gdi.SelectObject(canvas, before)
    gdi.GetDIBits(canvas, bitmap, 0, high, data, ctypes.create_string_buffer(head), 0)
    gdi.DeleteObject(bitmap)
    gdi.DeleteDC(canvas)
    user.ReleaseDC(None, screen)
    return wide, high, data.raw


class Desktop:
    """`with Desktop(exe) as desktop:` makes the desktop and a new home for the program, and cleans up afterwards."""

    def __init__(self, program):
        self.program = Path(program).resolve()
        self.name = f"Hyper-Suite test {os.getpid()} {time.time_ns()}"
        self.home = ROOT / "target" / "tests" / f"{os.getpid()}-{time.time_ns()}"

    def __enter__(self):
        self.handle = user.CreateDesktopW(self.name, None, None, 0, 0x10000000, None)
        if not self.handle or not user.SetThreadDesktop(self.handle):
            raise OSError("Windows gives no second desktop here. Run the tests as the signed-in user, not in a service.")
        self.roaming, self.local, self.files = (self.home / name for name in ("roaming", "local", "files"))
        for folder in (self.roaming, self.local, self.files, self.home / "temp"):
            folder.mkdir(parents=True)
        self.environment = {
            **os.environ, "APPDATA": str(self.roaming), "LOCALAPPDATA": str(self.local),
            "TEMP": str(self.home / "temp"), "TMP": str(self.home / "temp"),
        }
        # Ends everything that was started here, also if this script is ended in the middle
        self.job = kernel.CreateJobObjectW(None, None)
        limits = ctypes.create_string_buffer(144)
        struct.pack_into("<I", limits, 16, 0x2000)
        kernel.SetInformationJobObject(self.job, 9, limits, 144)
        return self

    def __exit__(self, *_):
        kernel.CloseHandle(self.job)
        for _ in range(40):
            shutil.rmtree(self.home, ignore_errors=True)
            if not self.home.exists():
                break
            time.sleep(0.1)

    def start(self, arguments, program=None):
        about, info = StartupInfo(), ProcessInfo()
        about.size, about.desktop = ctypes.sizeof(about), "WinSta0\\" + self.name
        line = ctypes.create_unicode_buffer(f'"{program or self.program}" {arguments}')
        names = "".join(f"{name}={value}\0" for name, value in sorted(self.environment.items(), key=lambda one: one[0].upper()))
        # Suspended until it belongs to the job, no console window, and names in Unicode
        flags = 0x4 | 0x08000000 | 0x400
        began = time.perf_counter()
        if not kernel.CreateProcessW(None, line, None, None, False, flags, ctypes.create_unicode_buffer(names + "\0"), str(self.files), ctypes.byref(about), ctypes.byref(info)):
            raise ctypes.WinError(ctypes.get_last_error())
        kernel.AssignProcessToJobObject(self.job, info.process)
        kernel.ResumeThread(info.thread)
        kernel.CloseHandle(info.thread)
        return Program(self, info, began)

    def windows(self):
        """Handle, class and process of every window that is shown."""
        found = []

        def each(window, _):
            if user.IsWindowVisible(window):
                name, owner = ctypes.create_unicode_buffer(100), w.DWORD()
                user.GetClassNameW(window, name, 100)
                user.GetWindowThreadProcessId(window, ctypes.byref(owner))
                found.append((window, name.value, owner.value))
            return True

        user.EnumDesktopWindows(self.handle, ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)(each), 0)
        return found

    def log(self):
        """What the program wrote into its log."""
        path = self.roaming / "Hyper Desktop" / "log.txt"
        return path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""


class GraphicsCard:
    """How much of the graphics card processes use, from the counters of Windows. The Task Manager uses the same ones."""

    def __init__(self):
        self.library, self.query, self.counter = ctypes.WinDLL("pdh"), pointer(), pointer()
        self.library.PdhOpenQueryW(None, None, ctypes.byref(self.query))
        self.there = self.library.PdhAddEnglishCounterW(self.query, "\\GPU Engine(*)\\Utilization Percentage", None, ctypes.byref(self.counter)) == 0
        self.begin()

    def begin(self):
        self.there = self.there and self.library.PdhCollectQueryData(self.query) == 0

    def used(self):
        """Percent for each process id since `begin`, or None on a PC without these counters."""
        if not self.there or self.library.PdhCollectQueryData(self.query):
            return None
        size, count = w.DWORD(), w.DWORD()
        self.library.PdhGetFormattedCounterArrayW(self.counter, 0x200, ctypes.byref(size), ctypes.byref(count), None)
        data = ctypes.create_string_buffer(size.value or 1)
        if self.library.PdhGetFormattedCounterArrayW(self.counter, 0x200, ctypes.byref(size), ctypes.byref(count), data):
            return None
        shares = {}
        for index in range(count.value):
            name, _, value = struct.unpack_from("<QQd", data, index * 24)
            owner = int(ctypes.wstring_at(name).split("_")[1])
            shares[owner] = shares.get(owner, 0) + value
        return shares


def processor_name():
    """Such as "12th Gen Intel(R) Core(TM) i5-12400F"."""
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
        return winreg.QueryValueEx(key, "ProcessorNameString")[0].strip()


def windows_version():
    return subprocess.run("ver", shell=True, capture_output=True, text=True, creationflags=0x08000000).stdout.strip()
