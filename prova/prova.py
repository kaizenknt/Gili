from base import *
resolucao(1920,1080)
config(Ativada=True,EstiloAtivo='Mac',AtualizarSozinho=False,IniciarProprio=True,PrecisaDoPrincipal=False)
def rod(c): r=subprocess.run(c,shell=True,capture_output=True,text=True,errors='replace'); return (r.returncode,(r.stdout+r.stderr).strip()[:1500])
def exps(): return sorted(q.pid for q in psutil.process_iter(['name']) if q.info['name']=='explorer.exe')
def linha(s):
    t=time.time(); antes=None; r=[]
    while time.time()-t<s:
        a=(tuple(exps()),bool(u.GetShellWindow()))
        if a!=antes: r.append((round(time.time()-t,1),)+a); antes=a
        time.sleep(.05)
    return r
def por(k_,n_,v,t=1):
    import winreg as R
    with R.CreateKey(R.HKEY_CURRENT_USER,k_) as h: R.SetValueEx(h,n_,0,t,v)
def ilha(): return [q for q in psutil.process_iter(['name','cmdline']) if q.info['name']=='IlhaNativa.exe' and '--vigia' not in str(q.info['cmdline'])]
def matar():
    for q in ilha(): q.kill()
    time.sleep(7)
def nossa():
    i={q.pid for q in ilha()}; h=None; r=False; ordem=[]
    while 1:
        h=u.FindWindowExW(None,C.c_void_p(h) if h else None,'Shell_TrayWnd',None)
        if not h: break
        pid=W.DWORD(); u.GetWindowThreadProcessId(C.c_void_p(h),C.byref(pid)); ordem.append('nossa' if pid.value in i else 'windows')
    return ordem
u.FindWindowExW.restype=C.c_void_p
def dock():
    i=ImageGrab.grab(bbox=(1400,900,1401,1080)).convert('RGB')
    ys=[900+y for y in range(180) if 140<i.getpixel((0,y))[0]<200 and max(i.getpixel((0,y)))-min(i.getpixel((0,y)))<6]
    r=W.RECT(); u.SystemParametersInfoW(48,0,C.byref(r),0); h=C.c_void_p(u.FindWindowW('Shell_TrayWnd',None) or 0); q=W.RECT(); u.GetWindowRect(h,C.byref(q))
    return (ys[:1],r.top,r.bottom,'barra',q.top,q.bottom,bool(u.IsWindowVisible(h)))
def segue(s):
    t=time.time(); antes=None; r=[]
    while time.time()-t<s:
        e=exps(); a=(max(e) if e else 0,tuple(nossa()),dock())
        if a!=antes: r.append((round(time.time()-t,1),)+a); antes=a
        time.sleep(.1)
    return r
def quedas(): return rod('powershell -c "(Get-WinEvent -FilterHashtable @{LogName=\'Application\';ProviderName=\'Application Error\'} -ea 0 | measure).Count"')[1]
try:
    time.sleep(3); por(r'Software\Microsoft\Windows\CurrentVersion\Run','Ilha',f'"{EXE}" --ao-ligar')
    p=subprocess.Popen([EXE,'--ao-ligar']); time.sleep(5); diz('aberta com o windows ja pronto:',nossa()); time.sleep(12); p.kill(); time.sleep(6)
    ed=subprocess.Popen([r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe','--no-first-run','--start-maximized','--user-data-dir='+os.path.abspath('perfil'),'about:blank'])
    for v in range(3):
        rod('taskkill /f /im explorer.exe'); time.sleep(2)
        if not ilha(): rod('powershell -c "Start-ScheduledTask -TaskName (Get-ScheduledTask -TaskName \'Ilha ao entrar*\').TaskName"'); time.sleep(1.5)
        subprocess.Popen('explorer.exe'); diz(v,'\n   '.join(map(str,segue(18))))
        foto('fim')
        if v<1: matar()
    def area():
        r=W.RECT(); u.SystemParametersInfoW(48,0,C.byref(r),0); return (r.left,r.top,r.right,r.bottom)
    for est in ('Mac','Retro','Windows7','Vidro','Foco','Mac'):
        config(EstiloAtivo=est); time.sleep(4); diz(est,area(),[(j[1],j[3]) for j in janelas() if j[1].startswith('Ilha') and j[3][2]-j[3][0]>400][:6]); foto(est)
    for lado in ('Esquerda','Direita','Embaixo'):
        config(DockPosicao=lado); time.sleep(3); diz(lado,area()); foto(lado)
    for q in ilha(): q.terminate()
    time.sleep(7); diz('sem a ilha',area()); foto('sem')
except Exception: diz(traceback.format_exc())
