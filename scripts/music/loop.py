"""Finds loop points: the pair of moments whose last 4 s sound most alike, so the music can jump
from the later one back to the earlier one without a seam."""
import sys, subprocess, numpy as np, json
SR=22050; HOP=512; NFFT=4096
def load(p, sr, ch):
    raw = subprocess.run(["ffmpeg","-v","error","-i",p,"-ac",str(ch),"-ar",str(sr),"-f","f32le","-"],capture_output=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1,ch)
def feats(x):
    win=np.hanning(NFFT).astype(np.float32)
    n=(len(x)-NFFT)//HOP
    idx=np.arange(NFFT)[None,:]+HOP*np.arange(n)[:,None]
    S=np.abs(np.fft.rfft(x[idx]*win,axis=1))
    f=np.fft.rfftfreq(NFFT,1/SR)
    # chroma
    ok=(f>55)&(f<4000)
    pc=(np.round(12*np.log2(f[ok]/440))%12).astype(int)
    C=np.zeros((n,12),np.float32)
    for k in range(12): C[:,k]=S[:,ok][:,pc==k].sum(1)
    C=np.log1p(C*10)
    # band energies (timbre / rhythm)
    edges=[0,150,400,1000,2500,6000,11025]
    B=np.stack([np.log1p(S[:,(f>=a)&(f<b)].sum(1)) for a,b in zip(edges,edges[1:])],1)
    F=np.concatenate([C, B*1.5],1)
    F-=F.mean(0); F/=np.linalg.norm(F,axis=1,keepdims=True)+1e-9
    rms=np.sqrt((x[idx]**2).mean(1))
    return F,rms
def find(p, minlen):
    x=load(p,SR,1)[:,0]
    F,rms=feats(x); n=len(F); t=lambda i:i*HOP/SR
    db=20*np.log10(rms/rms.max()+1e-9)
    # body end: last frame before final fade (smoothed loudness falls 10dB below median)
    sm=np.convolve(db,np.ones(43)/43,'same'); med=np.median(sm)
    end=n-1
    while end>0 and sm[end]<med-8: end-=1
    W=int(4/ (HOP/SR))  # 4s context window
    Aidx=np.arange(W, int(n*0.45)); Bidx=np.arange(int(n*0.4), end-20)
    M=F[Bidx]@F[Aidx].T
    C=M.copy()
    for r in range(1,len(Bidx)): C[r,1:]+=C[r-1,:-1]
    score=np.full_like(C,-1e9)
    score[W:,W:]=(C[W:,W:]-C[:-W,:-W])/W
    L=(Bidx[:,None]-Aidx[None,:])*HOP/SR
    score[L<minlen]=-1e9
    # loudness continuity: A and B similar level
    score-=np.abs(sm[Bidx][:,None]-sm[Aidx][None,:])*0.02
    score+=L*0.0008  # mild preference for longer loops
    r,c=np.unravel_index(np.argmax(score),score.shape)
    a,b=Aidx[c],Bidx[r]
    return t(a),t(b),float(score[r,c]),t(end)
if __name__=="__main__":
    out={}
    for p in sys.argv[1:]:
        a,b,s,e=find(p,45)
        name=p.split('/')[-1][:-4]
        out[name]=(a,b)
        print(f"{name:14s} A {a:6.2f}  B {b:6.2f}  loop {b-a:6.1f}s  score {s:.3f}  body_end {e:.1f}")
    json.dump(out,open("points.json","w"),indent=1)
