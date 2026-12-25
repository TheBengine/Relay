"""A harmless window to share: a clock, a counter and a moving bar. 'still' stops everything that moves. Draws with every picture of the screen and writes how many that is: a share can never show more than its window draws. Closes by itself after 30 minutes."""
import ctypes, sys, time
from ctypes import wintypes as wt
u, g, k = ctypes.WinDLL('user32'), ctypes.WinDLL('gdi32'), ctypes.WinDLL('kernel32'); dwm = ctypes.WinDLL('dwmapi'); still = 'still' in sys.argv; T0 = time.time(); LRESULT = ctypes.c_ssize_t
PROC = ctypes.WINFUNCTYPE(LRESULT, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
class WNDCLASS(ctypes.Structure): _fields_ = [('style', wt.UINT), ('proc', PROC), ('a', ctypes.c_int), ('b', ctypes.c_int), ('inst', wt.HINSTANCE), ('icon', wt.HANDLE), ('cursor', wt.HANDLE), ('brush', wt.HANDLE), ('menu', wt.LPCWSTR), ('name', wt.LPCWSTR)]
class PAINT(ctypes.Structure): _fields_ = [('dc', wt.HDC), ('erase', wt.BOOL), ('rc', wt.RECT), ('r', wt.BOOL), ('i', wt.BOOL), ('x', ctypes.c_byte * 32)]
for f, res, args in ((u.DefWindowProcW, LRESULT, [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]), (u.CreateWindowExW, wt.HWND, [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD] + [ctypes.c_int] * 4 + [wt.HWND, wt.HMENU, wt.HINSTANCE, wt.LPVOID]),
                     (u.BeginPaint, wt.HDC, [wt.HWND, ctypes.POINTER(PAINT)]), (u.EndPaint, wt.BOOL, [wt.HWND, ctypes.POINTER(PAINT)]), (u.FillRect, ctypes.c_int, [wt.HDC, ctypes.POINTER(wt.RECT), wt.HANDLE]), (u.DrawTextW, ctypes.c_int, [wt.HDC, wt.LPCWSTR, ctypes.c_int, ctypes.POINTER(wt.RECT), wt.UINT]),
                     (u.UpdateWindow, wt.BOOL, [wt.HWND]), (u.PeekMessageW, wt.BOOL, [ctypes.POINTER(wt.MSG), wt.HWND, wt.UINT, wt.UINT, wt.UINT]), (u.InvalidateRect, wt.BOOL, [wt.HWND, wt.LPVOID, wt.BOOL]), (u.GetClientRect, wt.BOOL, [wt.HWND, ctypes.POINTER(wt.RECT)]), (u.DestroyWindow, wt.BOOL, [wt.HWND]), (u.LoadCursorW, wt.HANDLE, [wt.HINSTANCE, wt.LPVOID]),
                     (g.CreateSolidBrush, wt.HANDLE, [wt.DWORD]), (g.SelectObject, wt.HANDLE, [wt.HDC, wt.HANDLE]), (g.CreateFontW, wt.HANDLE, [ctypes.c_int] * 5 + [wt.DWORD] * 8 + [wt.LPCWSTR]), (g.SetTextColor, wt.DWORD, [wt.HDC, wt.DWORD]), (g.SetBkMode, ctypes.c_int, [wt.HDC, ctypes.c_int]), (k.GetModuleHandleW, wt.HMODULE, [wt.LPCWSTR])):
    f.restype, f.argtypes = res, args
back, bar = g.CreateSolidBrush(0x402A1E), g.CreateSolidBrush(0x4FC3F7); big, small = (g.CreateFontW(h, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, 'Segoe UI') for h in (90, 22)); count, rate = [0], [0]
def proc(h, m, w, l):
    if m == 0x0F:
        p = PAINT(); dc = u.BeginPaint(h, ctypes.byref(p)); r = wt.RECT(); u.GetClientRect(h, ctypes.byref(r)); u.FillRect(dc, ctypes.byref(r), back); g.SetBkMode(dc, 1); g.SetTextColor(dc, 0xFFFFFF)
        x = 0 if still else count[0] * 9 % max(1, r.right); u.FillRect(dc, ctypes.byref(wt.RECT(x, r.bottom - 90, x + 60, r.bottom - 30)), bar)
        g.SelectObject(dc, big); u.DrawTextW(dc, 'STILLE' if still else f'{time.strftime("%H:%M:%S")}  {count[0]:05d}', -1, ctypes.byref(wt.RECT(0, 60, r.right, 200)), 1)
        g.SelectObject(dc, small); u.DrawTextW(dc, f'Relay-test: vinduet må gerne deles. The quick brown fox 0123456789 æøå. Tegner {rate[0]}/s', -1, ctypes.byref(wt.RECT(0, 230, r.right, 280)), 1); u.EndPaint(h, ctypes.byref(p)); return 0
    if m == 0x14: return 1
    if m == 0x02: u.PostQuitMessage(0); return 0
    return u.DefWindowProcW(h, m, w, l)
keep = PROC(proc); me = k.GetModuleHandleW(None); c = WNDCLASS(0, keep, 0, 0, me, None, u.LoadCursorW(None, ctypes.c_void_p(32512)), back, None, 'RelayTestWindow'); u.RegisterClassW(ctypes.byref(c))
h = u.CreateWindowExW(0, 'RelayTestWindow', 'Relay testvindue', 0x10CF0000, 80, 80, 1000, 480, None, None, me, None)
m, since, drawn = wt.MSG(), time.perf_counter(), 0
while time.time() - T0 < 1800:
    while u.PeekMessageW(ctypes.byref(m), None, 0, 0, 1):
        if m.message == 0x12: sys.exit()
        u.TranslateMessage(ctypes.byref(m)); u.DispatchMessageW(ctypes.byref(m))
    # Not SetTimer: Windows rounds 33 ms up to 47, which is 21 pictures a second.
    if still or dwm.DwmFlush(): time.sleep(0.01)
    if not still:
        count[0] += 1; drawn += 1; now = time.perf_counter()
        if now - since >= 1: rate[0] = round(drawn / (now - since)); since, drawn = now, 0; print("draws", rate[0], flush=True) if sys.stdout else None
        u.InvalidateRect(h, None, False); u.UpdateWindow(h)
