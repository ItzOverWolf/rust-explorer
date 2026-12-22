"""Finds the windows a program has open."""
import ctypes as c, ctypes.wintypes as w

u = c.WinDLL('user32')
u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
u.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.SendMessageW.restype = c.c_ssize_t
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]


def windows(pid):
    """(handle, title, class) of every visible window of this program."""
    out = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def each(h, _):
        p = w.DWORD()
        u.GetWindowThreadProcessId(h, c.byref(p))
        if p.value == pid and u.IsWindowVisible(h):
            title, kind = c.create_unicode_buffer(200), c.create_unicode_buffer(200)
            u.GetWindowTextW(h, title, 200)
            u.GetClassNameW(h, kind, 200)
            out.append((h, title.value, kind.value))
        return True

    u.EnumWindows(each, 0)
    return out
