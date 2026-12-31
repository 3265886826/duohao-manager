"""Windows runner integration test: install, launch, check UI, overwrite install."""
import ctypes, glob, os, subprocess, sys, time
sys.stdout.reconfigure(encoding="utf-8", errors="replace")

fails = []
def check(name, ok, detail=""):
    print(f"[{'PASS' if ok else 'FAIL'}] {name} {detail}", flush=True)
    if not ok: fails.append(name)

installers = glob.glob("src-tauri/target/**/bundle/nsis/*.exe", recursive=True)
check("installer exists", bool(installers), str(installers))
if not installers: sys.exit(1)
inst = os.path.abspath(installers[0])
print("installer:", inst, os.path.getsize(inst))

def silent_install():
    r = subprocess.run([inst, "/S"], timeout=300)
    return r.returncode

rc = silent_install()
check("silent install rc=0", rc == 0, f"rc={rc}")
time.sleep(3)

roots = [os.path.expandvars(r"%LOCALAPPDATA%\Diehao"),
         os.path.expandvars(r"%LOCALAPPDATA%\多号管家"),
         os.path.expandvars(r"%LOCALAPPDATA%\Programs\多号管家"),
         os.path.expandvars(r"%ProgramFiles%\多号管家")]
app_exe = singbox = None
for root in roots:
    print("scan", root, os.path.isdir(root), flush=True)
    for p in glob.glob(os.path.join(root, "*.exe")):
        low = p.lower()
        if "sing-box" in low: singbox = p
        elif "多号管家" in p or "account" in low: app_exe = p
check("app exe installed", bool(app_exe), str(app_exe))
check("sing-box bundled", bool(singbox) and os.path.getsize(singbox) > 1_000_000,
      f"{singbox} {os.path.getsize(singbox) if singbox else 0}")
if not app_exe: sys.exit(1)

proc = subprocess.Popen([app_exe])
time.sleep(20)
check("app process alive after 20s", proc.poll() is None, f"pid={proc.pid}")

# window title via EnumWindows
titles = []
user32 = ctypes.windll.user32
@ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
def cb(hwnd, _):
    if user32.IsWindowVisible(hwnd):
        n = user32.GetWindowTextLengthW(hwnd)
        if n:
            buf = ctypes.create_unicode_buffer(n + 1)
            user32.GetWindowTextW(hwnd, buf, n + 1)
            pid = ctypes.c_ulong()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if pid.value == proc.pid:
                titles.append(buf.value)
    return True
user32.EnumWindows(cb, 0)
check("main window visible", bool(titles), str(titles))
check("window title has 多号管家", any("多号管家" in t for t in titles), str(titles))

# screenshot for artifact
try:
    subprocess.run([sys.executable, "-m", "pip", "install", "-q", "pillow"], timeout=180)
    from PIL import ImageGrab
    img = ImageGrab.grab()
    img.save("e2e-screenshot.png")
    colors = len(set(img.resize((80, 50)).getdata()))
    check("screenshot not blank", colors > 20, f"colors={colors} size={img.size}")
except Exception as e:
    check("screenshot", False, repr(e))

data_dirs = [os.path.expandvars(r"%APPDATA%\com.ldjx.accountmanager"),
             os.path.expandvars(r"%LOCALAPPDATA%\com.ldjx.accountmanager")]
check("data dir identifier unchanged", any(os.path.isdir(d) for d in data_dirs), str(data_dirs))

proc.terminate()
try: proc.wait(timeout=15)
except Exception: proc.kill()
time.sleep(3)
rc2 = silent_install()
check("overwrite install rc=0", rc2 == 0, f"rc={rc2}")

print("RESULT:", "ALL PASS" if not fails else f"FAILURES {fails}")
sys.exit(1 if fails else 0)
