import ctypes as C, ctypes.wintypes as W, subprocess, time, os, json, sys, traceback, psutil
from PIL import ImageGrab
sys.stdout.reconfigure(encoding='utf-8')
u=C.windll.user32; k=C.windll.kernel32
try: C.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
os.makedirs('fotos',exist_ok=True)
LOG=open('fotos/log.txt','w',encoding='utf-8')
def diz(*a): print(*a,flush=True); print(*a,file=LOG,flush=True)
PASTA=os.path.join(os.environ['APPDATA'],'Ilha'); os.makedirs(PASTA,exist_ok=True)
def config(**k): 
    p=os.path.join(PASTA,'config.json'); d=json.load(open(p,encoding='utf-8')) if os.path.exists(p) else {}
    d.update(k); json.dump(d,open(p,'w',encoding='utf-8'))
n=[0]
def foto(nome,area=None):
    n[0]+=1; f=f'fotos/{n[0]:02}-{nome}.png'
    try: ImageGrab.grab(bbox=area,all_screens=False).save(f); diz('foto',f)
    except Exception as e: diz('foto falhou',nome,e)
def mouse(x,y): u.SetCursorPos(x,y); u.mouse_event(1,1,0,0,0); u.mouse_event(1,C.c_ulong(-1).value,0,0,0)
def clique(x,y,d=False):
    mouse(x,y); time.sleep(.15); a,b=(8,16) if d else (2,4); u.mouse_event(a,0,0,0,0); time.sleep(.06); u.mouse_event(b,0,0,0,0)
def tecla(*vs):
    for v in vs: u.keybd_event(v,0,0,0); time.sleep(.02)
    for v in reversed(vs): u.keybd_event(v,0,2,0)
class KI(C.Structure): _fields_=[('vk',W.WORD),('scan',W.WORD),('fl',W.DWORD),('t',W.DWORD),('e',C.c_void_p)]
class IN(C.Structure):
    class U(C.Union): _fields_=[('ki',KI),('pad',C.c_ubyte*32)]
    _fields_=[('type',W.DWORD),('u',U)]
def escreve(s):
    for c in s:
        for f in (4,6):
            i=IN(); i.type=1; i.u.ki=KI(0,ord(c),f,0,None); u.SendInput(1,C.byref(i),C.sizeof(i))
        time.sleep(.03)
def mem(p):
    try: m=psutil.Process(p.pid).memory_info(); return 'privada %.1f MB, conjunto %.1f MB'%(m.private/2**20,m.rss/2**20)
    except Exception as e: return str(e)
def registro():
    try: return open(os.path.join(PASTA,'registro.log'),encoding='utf-8',errors='replace').read()
    except Exception as e: return str(e)
def resolucao(w,h):
    class DM(C.Structure): _fields_=[('n',W.WCHAR*32),('sv',W.WORD),('dv',W.WORD),('size',W.WORD),('ex',W.WORD),('fields',W.DWORD),('pad',C.c_byte*16),('c',C.c_short*5),('form',W.WCHAR*32),('lp',W.WORD),('bpp',W.DWORD),('w',W.DWORD),('h',W.DWORD),('fl',W.DWORD),('hz',W.DWORD),('r',W.DWORD*8)]
    d=DM(); d.size=C.sizeof(DM); d.fields=0x180000; d.w=w; d.h=h; r=u.ChangeDisplaySettingsW(C.byref(d),0); diz('resolucao',r,u.GetSystemMetrics(0),u.GetSystemMetrics(1))
def janelas(): 
    l=[]; 
    @C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
    def c(h,_):
        b=C.create_unicode_buffer(200); u.GetWindowTextW(h,b,200); q=C.create_unicode_buffer(100); u.GetClassNameW(h,q,100); r=W.RECT(); u.GetWindowRect(h,C.byref(r))
        if u.IsWindowVisible(h): l.append((h,q.value,b.value,(r.left,r.top,r.right,r.bottom)))
        return True
    u.EnumWindows(c,0); return l
EXE=os.path.abspath(r'IlhaRust\target\release\IlhaNativa.exe')
