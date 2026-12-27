"""Cuts the generated (now Classic) soundtrack (Reference/Facet Music/*.mp3) into seamless loops and short
stings, loudness-matched, as OGG. Loop points came from loop.py (`python3 loop.py <mp3s>`).
Usage: python3 scripts/music/render.py assets/music/classic ["Reference/Facet Music/"]"""
import subprocess, numpy as np, sys
from loop import load, feats, SR as FSR, HOP
SR=44100
SRC=sys.argv[2] if len(sys.argv)>2 else "Reference/Facet Music/"  # the generated mp3s, relative to the repo root
if not SRC.endswith("/"): SRC+="/"
OUT=sys.argv[1]
def align(x, a, b, span=0.03):
    """Nudge b (samples) so the audio just before b best matches the audio just before a."""
    n=int(0.25*SR); lag=int(span*SR)
    ref=x[a-n:a].mean(1)
    best=(-1e9,0)
    for d in range(-lag,lag+1,2):
        seg=x[b+d-n:b+d].mean(1)
        c=float(ref@seg)/(np.linalg.norm(ref)*np.linalg.norm(seg)+1e-9)
        if c>best[0]: best=(c,d)
    return b+best[1], best[0]
GAIN={'boss': -3.0, 'build_ash': -2.5, 'build_autumn': -4.4, 'build_marsh': -4.5, 'build_meadow': -4.6, 'build_snow': -4.4, 'defeat': -5.6, 'defeat_sting': -1.0, 'editor': -4.2, 'final_wave': -2.5, 'title': -2.9, 'victory': -4.8, 'victory_sting': -2.8, 'wave1': -2.1, 'wave2': -2.2, 'wave_late': -2.7}
def write(name, y):
    y=y*10**(GAIN[name]/20)
    y=np.clip(y,-1,1).astype(np.float32)
    subprocess.run(["ffmpeg","-v","error","-y","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-c:a","libvorbis","-q:a","5",f"{OUT}/{name}.ogg"],input=y.tobytes(),check=True)
def make_loop(src, name, A, B, xf):
    x=load(SRC+src+".mp3",SR,2)
    a=int(A*SR); b=int(B*SR)
    b,c=align(x,a,b)
    k=int(xf*SR)
    y=x[a:b].copy()
    t=np.linspace(0,1,k,dtype=np.float32)[:,None]
    y[-k:]=x[b-k:b]*np.cos(t*np.pi/2)+x[a-k:a]*np.sin(t*np.pi/2)
    write(name,y); print(f"{name:14s} {len(y)/SR:6.1f}s  wave-corr {c:.2f}")
def best_splice(x1, ra, rb):
    """Most similar pair of frames (a in ra, b in rb), in seconds, using 1.5s context."""
    F,_=feats(x1); W=int(1.5*FSR/HOP)
    tf=lambda s:int(s*FSR/HOP)
    best=(-1e9,0,0)
    for i in range(tf(rb[0]),tf(rb[1])):
        for j in range(tf(ra[0]),tf(ra[1])):
            s=float((F[i-W:i]*F[j-W:j]).sum())/W
            if s>best[0]: best=(s,j,i)
    s,j,i=best; return j*HOP/FSR, i*HOP/FSR, s
def make_sting(src, name, start, ra, rb, end, fade):
    x1=load(SRC+src+".mp3",FSR,1)[:,0]
    A,B,s=best_splice(x1,ra,rb)
    x=load(SRC+src+".mp3",SR,2)
    a=int(A*SR); b=int(B*SR); b,c=align(x,a,b)
    k=int(0.35*SR); t=np.linspace(0,1,k,dtype=np.float32)[:,None]
    head=x[int(start*SR):a].copy()
    head[-k:]=x[a-k:a]*np.cos(t*np.pi/2)+x[b-k:b]*np.sin(t*np.pi/2)
    tail=x[b:int(end*SR)].copy()
    f=int(fade*SR); tail[-f:]*=np.linspace(1,0,f,dtype=np.float32)[:,None]**2
    y=np.concatenate([head,tail])
    write(name,y); print(f"{name:14s} {len(y)/SR:6.1f}s  splice {A:.2f}->{B:.2f}  sim {s:.2f} corr {c:.2f}")
loops=[("boss",11.0,105.1,.4),("build_ash",34.6,83.8,.3),("build_autumn",34.8,106.8,.6),("build_marsh",52.1,103.3,1.5),
 ("build_meadow",38.2,101.3,.8),("build_snow",43.6,103.6,.8),("defeat_loop",30.3,81.8,1.5),("editor",42.9,102.9,.8),
 ("final_wave",8.0,104.7,.8),("title",17.8,89.8,.6),("victory_loop",34.9,95.0,.8),("wave1",37.2,98.2,.3),
 ("wave2",18.6,68.7,.3),("wave_late",33.9,102.5,.6)]
for src,A,B,xf in loops:
    make_loop(src, src.replace("_loop",""), A,B,xf)
make_sting("victory_sting","victory_sting",1.0,(3.0,5.5),(12.0,14.2),17.8,2.0)
make_sting("defeat_sting","defeat_sting",0.45,(3.0,6.0),(44.5,47.5),51.5,2.5)
