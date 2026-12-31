import sys,glob,io,base64
from PIL import Image
f=sorted(glob.glob(f"{sys.argv[1]}/{sys.argv[2]}-*.png"))
seen,u=set(),[]
for x in f:
    i=Image.open(x).convert("RGB"); i=i.crop((0,0,i.width,60)); b=i.tobytes()
    if b not in seen: seen.add(b); u.append(i)
n=max(1,len(u)//24) if sys.argv[2]=="real" else 1; u=u[::n][:24]
o=Image.new("RGB",(1400,60*((len(u)+1)//2)))
for k,i in enumerate(u): o.paste(i.resize((700,60)),(k%2*700,k//2*60))
b=io.BytesIO(); o.save(b,"JPEG",quality=55); print(sys.argv[2],len(f),len(seen),"picture",base64.b64encode(b.getvalue()).decode())
