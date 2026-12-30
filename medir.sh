#!/bin/sh
set -eu
app="$(cd "$(dirname "$0")" && pwd)/nitropaint"
tmp=$(mktemp -d)
cleanup() {
    if [ -n "${pid:-}" ]; then kill "$pid" 2>/dev/null || true; fi
    rm -rf -- "$tmp"
}
trap cleanup EXIT
cd "$tmp"
Xvfb -displayfd 3 -screen 0 1280x850x24 -nolisten tcp 3>display &
pid=$!
for i in $(seq 1 100); do
    if [ -s display ]; then break; fi
    sleep 0.05
done
test -s display
export DISPLAY=":$(cat display)" APP="$app"
python3 - <<'PY'
import ctypes as c,time,subprocess as sp,os,re
from pathlib import Path
x=c.CDLL('libX11.so.6')
x.XOpenDisplay.restype=c.c_void_p
d=c.c_void_p(x.XOpenDisplay(None))
assert d
def event(kind,a=0,b=0,key=1,mods=0):
 e=(c.c_long*24)()
 e[0]=kind;e[4]=win
 s=c.cast(e,c.POINTER(c.c_int))
 s[16]=a;s[17]=b;s[21]=key;s[20]=mods
 x.XSendEvent(d,win,0,0,c.byref(e));x.XFlush(d)
def click(a,b):
 event(4,a,b);event(5,a,b)
def stroke(y):
 event(4,42,118+8+y);event(6,382,126+y);event(5,732,126+y)
def key(k):
 event(2,key=x.XKeysymToKeycode(d,ord(k)),mods=4)
def enter():event(2,key=x.XKeysymToKeycode(d,0xff0d))
def mem(tag):
 time.sleep(.4)
 assert p.poll()==None,p.returncode
 st=Path(f'/proc/{p.pid}/smaps_rollup').read_text()
 print(tag,*[int(re.search('^'+k+r':\s+(\d+)',st,re.M)[1]) for k in ['Rss','Pss','Private_Dirty','Private_Clean']],flush=True)
print('Tracos RSS_KiB PSS_KiB Privado_sujo_KiB Privado_limpo_KiB')
p=sp.Popen([os.environ['APP']])
try:
 time.sleep(.35)
 tree=sp.check_output(['xwininfo','-root','-tree']).decode()
 win=int(re.search(r'(0x\w+) ".*NitroPaint',tree)[1],16)
 mem('idle')
 for i in range(30):
  stroke(10+i*15)
  if i in [0,9,29]:mem(str(i+1))
 for _ in range(30):key("z")
 mem("desfazer30")
finally:p.terminate();p.wait()
PY
