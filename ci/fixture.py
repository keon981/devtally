import subprocess,os,random,time,sys
home=sys.argv[1]; random.seed(4)
open(home+'/.gitconfig','w').write('[user]\n name=Kai\n email=kai@example.com\n[init]\n defaultBranch=main\n')
now=int(time.time()); D=86400
people=[('Kai','kai@example.com'),('Mina Chen','mina@example.com'),('Tom','tom@example.com')]
def repo(path,files,n,days,last,mine):
    p=os.path.join(home,'Projects',path); os.makedirs(p)
    out=[]; env=dict(os.environ,HOME=home)
    subprocess.run(['git','init','-q',p],env=env,check=True)
    ts=sorted(random.randint(0,days*D) for _ in range(n)); content={f:[] for f in files}; mark=0
    for t in ts:
        t=now-last*D-days*D+t; t-= t%D; t+=random.choice([9,10,11,14,15,16,17,21])*3600+random.randint(0,3500)
        t=min(t,now-last*D-60)
        who=people[0] if random.random()<mine else random.choice(people[1:])
        fs=random.sample(files,min(len(files),random.choice([1,1,2,3])))
        out.append(f"commit refs/heads/main\nauthor {who[0]} <{who[1]}> {t} +0800\ncommitter {who[0]} <{who[1]}> {t} +0800\ndata 4\nwork")
        for f in fs:
            c=content[f]; k=random.randint(3,40)
            if c and random.random()<.5: i=random.randrange(len(c)); del c[i:i+k]
            c[random.randint(0,len(c)):0]=[f"let v{random.randint(0,99999)} = {random.randint(0,999)};" for _ in range(k)]
            d="\n".join(c)+"\n"; out.append(f"M 100644 inline {f}\ndata {len(d)}\n{d}")
    subprocess.run(['git','-C',p,'fast-import','--quiet'],input="\n".join(out).encode()+b"\n",env=env,check=True)
    subprocess.run(['git','-C',p,'checkout','-qf','main'],env=env,check=True)
    return p
a=repo('storefront',['src/cart/checkout.ts','src/cart/totals.ts','src/api/client.ts','src/pages/index.tsx','src/pages/product/[slug].tsx','styles/main.css','README.md','scripts/release.py','package.json','src/i18n/zh-Hant.json','src/hooks/useCart.ts','src/hooks/useAuth.ts','src/lib/money.ts','src/lib/date.ts','tests/cart.test.ts','tests/api.test.ts','docs/setup.md'],640,700,1,.55)
os.makedirs(a+'/node_modules/react'); open(a+'/node_modules/react/index.js','wb').write(os.urandom(60_000_000))
b=repo('raster-engine',['src/lib.rs','src/tile.rs','src/simd.rs','Cargo.toml','benches/tile.rs'],210,400,20,1)
os.makedirs(b+'/target/debug'); open(b+'/target/debug/x','wb').write(os.urandom(140_000_000))
repo('clients/acme-dashboard',['app/main.py','app/models.py','app/views.py','web/index.html','web/app.js'],150,300,75,.7)
repo('clients/north-api',['cmd/server/main.go','internal/db/db.go','internal/http/router.go'],90,200,200,.2)
repo('dotfiles',['zshrc.sh','init.lua'],34,900,3,1)
p=home+'/Projects/new-idea'; subprocess.run(['git','init','-q',p],env=dict(os.environ,HOME=home))
os.makedirs(home+'/Projects/corrupted/.git')
