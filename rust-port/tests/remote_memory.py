"""Buffers in the memory of a test process, for messages that pass pointers."""
import ctypes
from ctypes import wintypes

SCI_SETPROPERTY = 4004

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
user32 = ctypes.WinDLL("user32", use_last_error=True)
for name, arguments, result in [
    ("OpenProcess", [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD], wintypes.HANDLE),
    ("CloseHandle", [wintypes.HANDLE], wintypes.BOOL),
    ("VirtualAllocEx", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t,
                        wintypes.DWORD, wintypes.DWORD], ctypes.c_void_p),
    ("VirtualFreeEx", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t,
                       wintypes.DWORD], wintypes.BOOL),
    ("WriteProcessMemory", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p,
                            ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)], wintypes.BOOL),
    ("ReadProcessMemory", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p,
                           ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)], wintypes.BOOL),
]:
    function = getattr(kernel32, name)
    function.argtypes = arguments
    function.restype = result
user32.SendMessageTimeoutW.argtypes = [
    wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
    wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t),
]
user32.SendMessageTimeoutW.restype = ctypes.c_ssize_t


def send(hwnd, message, wparam=0, lparam=0):
    """A broken lexer must fail the smoke test instead of hanging its runner."""
    result = ctypes.c_size_t()
    if not user32.SendMessageTimeoutW(hwnd, message, wparam, lparam, 2, 10000,
                                      ctypes.byref(result)):
        raise ctypes.WinError(ctypes.get_last_error() or 1460)
    return ctypes.c_ssize_t(result.value).value


class RemoteMemory:
    def __init__(self, process):
        self.process = process
        self.handle = kernel32.OpenProcess(0x0038, False, process.pid)
        if not self.handle:
            raise ctypes.WinError(ctypes.get_last_error())
        self.allocations = set()

    def allocate(self, content=b"", capacity=None):
        size = max(1, capacity or len(content) + 1)
        if len(content) > size:
            raise ValueError("Remote buffer is too small")
        address = kernel32.VirtualAllocEx(self.handle, None, size, 0x3000, 4)
        if not address:
            raise ctypes.WinError(ctypes.get_last_error())
        self.allocations.add(address)
        if content:
            buffer = ctypes.create_string_buffer(content, len(content))
            written = ctypes.c_size_t()
            if not kernel32.WriteProcessMemory(self.handle, address, buffer, len(content),
                                                ctypes.byref(written)) or written.value != len(content):
                raise ctypes.WinError(ctypes.get_last_error())
        return address

    def read(self, address, size):
        buffer = ctypes.create_string_buffer(size)
        actual = ctypes.c_size_t()
        if not kernel32.ReadProcessMemory(self.handle, address, buffer, size,
                                           ctypes.byref(actual)) or actual.value != size:
            raise ctypes.WinError(ctypes.get_last_error())
        return buffer.raw

    def free(self, address):
        if address in self.allocations:
            if not kernel32.VirtualFreeEx(self.handle, address, 0, 0x8000):
                raise ctypes.WinError(ctypes.get_last_error())
            self.allocations.remove(address)

    def text_message(self, editor, message, text, wparam=0):
        pointer = self.allocate(text + b"\0")
        try:
            return send(editor, message, wparam, pointer)
        finally:
            self.free(pointer)

    def property(self, editor, name, value):
        first = self.allocate(name.encode("utf-8") + b"\0")
        second = self.allocate(str(value).encode("utf-8") + b"\0")
        try:
            send(editor, SCI_SETPROPERTY, first, second)
        finally:
            self.free(second)
            self.free(first)

    def close(self):
        # The only handle and allocations belong to the process launched here.
        if self.process.poll() is None:
            for address in list(self.allocations):
                self.free(address)
        self.allocations.clear()
        kernel32.CloseHandle(self.handle)
