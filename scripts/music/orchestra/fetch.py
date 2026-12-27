"""Downloads the recordings the scores use (1.3 GB) from VSCO 2 Community Edition (CC0)."""
import json,os,urllib.request,urllib.parse
from concurrent.futures import ThreadPoolExecutor
root=os.path.expanduser(os.environ.get('VSCO','~/.cache/facet-orchestra/vsco'))
UA={'User-Agent':'Mozilla/5.0 (compatible; asset-fetch)'}
TREE='https://api.github.com/repos/sgossner/VSCO-2-CE/git/trees/master?recursive=1'
want=['Brass/F Horn/stac','Brass/F Horn/sus','Brass/Tenor Trombone/stac','Brass/Tenor Trombone/sus','Brass/Trumpet/stac','Brass/Trumpet/sus','Brass/Trumpet/susvib','Brass/Tuba/stac','Brass/Tuba/sus',
'Percussion/Glock','Percussion/Marimba','Percussion/Timpani','Percussion/Timpani/Rolls','Percussion/Xylo','Strings/Cello Section/pizzT','Strings/Cello Section/spic','Strings/Cello Section/susvib','Strings/Cello Section/trem','Strings/Harp',
'Strings/Solo Contrabass/Pizz','Strings/Solo Contrabass/Spic','Strings/Solo Contrabass/SusVib','Strings/Solo Contrabass/Trem','Strings/Solo Violin/Arco Vib','Strings/Viola Section/pizz','Strings/Viola Section/spic','Strings/Viola Section/susvib','Strings/Viola Section/trem',
'Strings/Violin Section/Pizz','Strings/Violin Section/Spic','Strings/Violin Section/Trem','Strings/Violin Section/susVib','VSCO 1 Percussion/drums/bass','VSCO 1 Percussion/varMetal/Cymbals/clash','VSCO 1 Percussion/varMetal/Cymbals/susp','VSCO 1 Percussion/varMetal/triangle/1',
'VSCO 1 Percussion/drums/snare/drum1','VSCO 1 Percussion/drums/tenor/tenor_lower','Woodwinds/Bassoon/stac','Woodwinds/Bassoon/vib','Woodwinds/Clarinet/stac','Woodwinds/Clarinet/susLong','Woodwinds/Flute/expvib','Woodwinds/Flute/stac','Woodwinds/Flute/susvib','Woodwinds/Oboe/Stacc','Woodwinds/Oboe/Vib','Woodwinds/Piccolo/Sus','Woodwinds/Piccolo/Stac']
fs=[f for f in json.load(urllib.request.urlopen(urllib.request.Request(TREE,headers=UA),timeout=60))['tree'] if f['type']=='blob' and os.path.dirname(f['path']) in want and f['path'].lower().endswith('.wav')]
def get(f):
    p=os.path.join(root,f['path'])
    if os.path.exists(p) and os.path.getsize(p)==f['size']: return 0
    os.makedirs(os.path.dirname(p),exist_ok=True)
    u='https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/'+urllib.parse.quote(f['path'])
    for k in range(4):
        try:
            b=urllib.request.urlopen(urllib.request.Request(u,headers=UA),timeout=60).read()
            if len(b)==f['size']: open(p,'wb').write(b); return 0
        except Exception as e: err=e
    print('FAILED',f['path']); return 1
print(len(fs),'files',sum(f['size'] for f in fs)//10**6,'MB')
os.makedirs(os.path.join(os.path.dirname(root),'work'),exist_ok=True)
with ThreadPoolExecutor(12) as ex: print('failed:',sum(ex.map(get,fs)))
