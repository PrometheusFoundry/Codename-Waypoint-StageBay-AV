import html
OUT="/tmp/claude-0/diag/"
C={"done":("#E7F6EC","#1E7B3A","CONSTRUIT · VÉRIFIÉ"),"partial":("#FFF6DB","#9A6B00","PARTIEL"),
   "plan":("#EEF2FB","#3B5BA9","PLANIFIÉ"),"block":("#FDECEC","#B42318","BLOQUÉ"),"wait":("#F3ECFB","#6B3FA0","EN ATTENTE D'APPROBATION")}
INK="#1B1F24"; MUTED="#5B6573"; LINE="#9AA4B2"
def esc(s): return html.escape(s)
def box(x,y,w,h,title,sub="",st="plan",fs=20,badge=True):
    bg,fg,lab=C[st]
    s=f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{bg}" stroke="{fg}" stroke-width="2"/>'
    ty=y+34
    s+=f'<text x="{x+18}" y="{ty}" font-size="{fs}" font-weight="700" fill="{INK}">{esc(title)}</text>'
    for i,l in enumerate(sub.split("\n") if sub else []):
        s+=f'<text x="{x+18}" y="{ty+26+i*22}" font-size="15" fill="{MUTED}">{esc(l)}</text>'
    if badge:
        bw=len(lab)*8.2+20
        by=y+12 if w>500 else y+h-36
        s+=f'<rect x="{x+w-bw-12}" y="{by}" width="{bw}" height="24" rx="12" fill="{fg}"/><text x="{x+w-bw/2-12}" y="{by+17}" font-size="12" font-weight="700" fill="#fff" text-anchor="middle">{lab}</text>'
    return s
def arrow(x1,y1,x2,y2,label="",dash=False):
    d=' stroke-dasharray="6 5"' if dash else ''
    s=f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{LINE}" stroke-width="2.5" marker-end="url(#ah)"{d}/>'
    if label: s+=f'<text x="{(x1+x2)/2+8}" y="{(y1+y2)/2+5}" font-size="14" fill="{MUTED}">{esc(label)}</text>'
    return s
def legend(x,y,keys):
    s=""
    for k in keys:
        bg,fg,lab=C[k]
        s+=f'<rect x="{x}" y="{y}" width="18" height="18" rx="4" fill="{bg}" stroke="{fg}" stroke-width="2"/><text x="{x+26}" y="{y+14}" font-size="14" fill="{INK}">{lab}</text>'
        x+=len(lab)*8.5+60
    return s
def page(name,w,h,title,subtitle,body):
    svg=f'''<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Segoe UI, Inter, Arial, sans-serif">
<defs><marker id="ah" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="{LINE}"/></marker></defs>
<rect width="{w}" height="{h}" fill="#FFFFFF"/>
<rect width="{w}" height="8" fill="#1B1F24"/>
<text x="40" y="58" font-size="30" font-weight="800" fill="{INK}">{esc(title)}</text>
<text x="40" y="88" font-size="17" fill="{MUTED}">{esc(subtitle)}</text>
{body}
<text x="{w-40}" y="{h-18}" font-size="13" fill="{MUTED}" text-anchor="end">CablePath AV · feuille de route 2026-11-07 · statuts tirés des handoffs du dépôt</text>
</svg>'''
    open(OUT+name+".svg","w",encoding="utf-8").write(svg)
    open(OUT+name+".html","w",encoding="utf-8").write(f'<!doctype html><meta charset="utf-8"><style>html,body{{margin:0;background:#fff}}</style>{svg}')

# 1 Architecture
W,H=1600,1060
b=""
b+=f'<rect x="40" y="120" width="1250" height="880" rx="18" fill="none" stroke="{INK}" stroke-width="2" stroke-dasharray="10 6"/>'
b+=f'<text x="64" y="152" font-size="17" font-weight="700" fill="{INK}">Poste Windows 10/11 · 100 % local et hors ligne</text>'
b+=box(80,175,1170,95,"Interface Leptos (Rust → WebAssembly)","apps/desktop-ui · liste des tracés, détail, bannière DONNÉES SYNTHÉTIQUES · à venir : plan, éditeur de tracés, liste de câbles","done")
b+=arrow(665,270,665,305,"appels IPC")
b+=box(80,305,1170,95,"Coque Tauri 2.12.4","apps/desktop-tauri · commandes list_routes / calculate_route · CSP stricte · installateurs NSIS + MSI","done")
b+=arrow(665,400,665,435)
b+=box(80,435,1170,105,"Services applicatifs (crates/app-core)","ProjectSource + projet synthétique (fait) · à venir : imports en staging, révisions immuables,\naudit, invalidation des résultats périmés, approbation, exports","partial")
b+=arrow(300,540,300,585); b+=arrow(665,540,665,585); b+=arrow(1030,540,1030,585)
b+=box(80,585,380,150,"Adaptateurs d'import","DXF (crate dxf 0.6.2) · CSV / XLSX\nPDF (texte + calibration)\nDWG : reporté (ADR-0001)","plan",fs=19)
b+=box(480,585,370,150,"Cœur de calcul pur","crates/domain · longueurs en µm entiers\nsegments + règles nommées\nstock · constats · provenance","done",fs=19)
b+=box(870,585,380,150,"Adaptateurs d'export","CSV · XLSX (4 feuilles)\nPDF : liste + feuilles de tracés\ndepuis une révision figée","plan",fs=19)
b+=f'<text x="665" y="760" font-size="14" fill="{MUTED}" text-anchor="middle">Le cœur ne dépend d\'aucune UI, base de données ni parseur : mêmes entrées → mêmes longueurs</text>'
b+=arrow(665,770,665,805)
b+=box(80,805,560,160,"Persistance SQLite + migrations","project.sqlite · révisions, constats,\nhistorique des modifications du réviseur\ntransactions, schéma versionné","plan",fs=19)
b+=box(690,805,560,160,"Dossier projet sur disque","project.json · sources/originals (jamais modifiés)\nimport-manifests (SHA-256) · exports/<révision>\nbackups/","plan",fs=19)
b+=f'<rect x="1320" y="175" width="240" height="500" rx="14" fill="#F7F8FA" stroke="{LINE}" stroke-width="2"/>'
b+=f'<text x="1440" y="210" font-size="17" font-weight="700" fill="{INK}" text-anchor="middle">Contrat app-dto</text>'
for i,l in enumerate(["Miroir serde des types","du domaine.","","Longueurs inconnues =","null explicite :","l'UI n'invente jamais","une valeur et ne","refait aucun calcul.","","Fixtures UI générées","depuis le cœur."]):
    b+=f'<text x="1440" y="{245+i*24}" font-size="15" fill="{MUTED}" text-anchor="middle">{esc(l)}</text>'
b+=f'<rect x="1320" y="700" width="240" height="265" rx="14" fill="#FDECEC" stroke="#B42318" stroke-width="2"/>'
b+=f'<text x="1440" y="735" font-size="17" font-weight="700" fill="#B42318" text-anchor="middle">Interdit à l\'exécution</text>'
for i,l in enumerate(["✕ réseau requis","✕ cloud / télémétrie","✕ IA hébergée","✕ API payante","✕ données client dans git"]):
    b+=f'<text x="1350" y="{775+i*28}" font-size="16" fill="{INK}">{esc(l)}</text>'
b+=legend(40,1020,["done","partial","plan"])
page("cablepath-diagram-1-architecture",W,H,"1 · Architecture cible","Comment l'application est construite, couche par couche, et ce qui existe déjà",b)

# 2 Build order
W,H=1700,1240
cols=[("FAIT","oct. → 1er nov."),("MAINTENANT","clore la PR #1"),("ENSUITE","fondations projet"),("PUIS","import, revue, export"),("APRÈS ÉCHANTILLON","données réelles"),("v1.0","livraison")]
lanes=["Phase 0 · Découverte","Phase 1 · Domaine + projet","Phase 2 · Import","Phase 3 · Revue du dessin","Phase 4 · Takeoff + approb.","Phase 5 · Export + emballage","Phase 6 · Équipe (proposée)"]
x0,cw,y0,lh=250,240,190,140
b=""
for i,(c,sub) in enumerate(cols):
    x=x0+i*cw
    b+=f'<rect x="{x+4}" y="150" width="{cw-8}" height="{len(lanes)*lh+50}" rx="10" fill="{"#F7F8FA" if i%2==0 else "#FFFFFF"}"/>'
    b+=f'<text x="{x+cw/2}" y="172" font-size="15" font-weight="800" fill="{INK}" text-anchor="middle">{c}</text>'
    b+=f'<text x="{x+cw/2}" y="192" font-size="13" fill="{MUTED}" text-anchor="middle">{sub}</text>'
for j,l in enumerate(lanes):
    y=y0+20+j*lh
    b+=f'<text x="40" y="{y+60}" font-size="16" font-weight="700" fill="{INK}">{esc(l)}</text>'
    b+=f'<line x1="40" y1="{y+lh-4}" x2="{x0+6*cw}" y2="{y+lh-4}" stroke="#E3E7EC"/>'
chips=[
 (0,0,"M0.1–0.5 Spike DXF, ADR-0002","done"),(0,1,"M0.4 Valider ADR-0001","wait"),(0,4,"M0.6–0.9 Échantillons, DWG","block"),
 (1,0,"M1.0 Cœur de calcul","done"),(1,0,"M1.0a UI + coque Tauri","done"),(1,1,"M1.1 Clore la PR #1","wait"),
 (1,2,"M1.2 Stockage projet","plan"),(1,2,"M1.3–1.5 Sources, révisions","plan"),(1,3,"M1.6–1.7 Périmés, backup","plan"),
 (2,3,"M2.1–2.2 CSV/XLSX + diff","plan"),(2,3,"M2.3 DXF (synthétique)","plan"),(2,3,"M2.5–2.7 Mappage, blocs","plan"),(2,4,"M2.4 DXF réel","block"),
 (3,3,"M3.1–3.4 Plan + tracés","plan"),(3,4,"M3.5 Calibration PDF","plan"),
 (4,3,"M4.1–4.3 Liste + approbation","plan"),(4,4,"M4.4 Comparaison historique","plan"),
 (5,0,"M5.2 Installateur (silencieux)","partial"),(5,2,"M5.1 Build hors ligne","plan"),(5,3,"M5.4–5.6 Exports","plan"),(5,5,"M5.3/5.7/5.8 Install, licences","plan"),(5,5,"M5.9 Recette v1.0","block"),
 (6,5,"M6.1–6.3 Pilote 2e DT","wait"),
]
used={}
for lane,col,label,st in chips:
    k=(lane,col); n=used.get(k,0); used[k]=n+1
    x=x0+col*cw+10; y=y0+20+lane*lh+6+n*42
    bg,fg,_=C[st]
    b+=f'<rect x="{x}" y="{y}" width="{cw-20}" height="36" rx="8" fill="{bg}" stroke="{fg}" stroke-width="2"/><text x="{x+9}" y="{y+24}" font-size="13.5" font-weight="600" fill="{INK}">{esc(label)}</text>'
bx=x0+4*cw
b+=f'<line x1="{bx}" y1="150" x2="{bx}" y2="{y0+len(lanes)*lh+30}" stroke="#B42318" stroke-width="3" stroke-dasharray="8 6"/>'
b+=f'<rect x="{bx-235}" y="100" width="470" height="40" rx="10" fill="#B42318"/><text x="{bx}" y="126" font-size="15" font-weight="700" fill="#fff" text-anchor="middle">B1 · dessin autorisé requis à partir de cette ligne</text>'
b+=legend(40,H-70,["done","partial","plan","block","wait"])
b+=f'<text x="40" y="{H-92}" font-size="14" fill="{MUTED}">Tout ce qui est à gauche de la ligne rouge peut avancer sur données synthétiques, en attendant l\'échantillon.</text>'
page("cablepath-diagram-2-ordre-de-construction",W,H,"2 · Ordre de construction","Ce qui est fait, ce qui vient ensuite, et où l'échantillon de dessin bloque — sans dates inventées",b)

# 3 Pipeline
W,H=1700,840
steps=[("1. Enregistrer","copie ou lien\nSHA-256 de chaque fichier\noriginaux intouchés","plan"),
("2. Inventorier","types, versions DXF,\npages PDF, feuilles XLSX,\ndoublons","plan"),
("3. Parser en staging","valeurs brutes +\nprovenance (fichier,\ncellule, handle, page)","plan"),
("4. Mapper","calques, blocs, attributs,\ncolonnes → champs\nconfirmés par l'utilisateur","plan"),
("5. Résoudre","identité par tag exact\nseulement · conflits\naffichés, jamais fusionnés","plan"),
("6. Valider l'import","diff vs import précédent\ncommit après\nconfirmation","plan"),
("7. Calculer","cœur pur : segments\n+ règles approuvées\nmanquant = non résolu","done"),
("8. Réviser","édition, dispositions,\nraisons, historique\navant/après","plan"),
("9. Approuver + exporter","révision figée →\nCSV · XLSX · PDF\nID + version moteur","plan")]
b=""
bw,bh=480,170
for i,(t,s,st) in enumerate(steps):
    r,c=divmod(i,3)
    x=40+c*(bw+60); y=130+r*(bh+50)
    b+=box(x,y,bw,bh,t,s,st,fs=21)
    if c<2: b+=arrow(x+bw,y+bh/2,x+bw+58,y+bh/2)
    elif r<2: b+=f'<path d="M{x+bw/2},{y+bh} L{x+bw/2},{y+bh+25} L{40+bw/2},{y+bh+25} L{40+bw/2},{y+bh+48}" fill="none" stroke="{LINE}" stroke-width="2.5" marker-end="url(#ah)"/>'
b+=legend(40,H-40,["done","plan"])
page("cablepath-diagram-3-flux-de-donnees",W,H,"3 · Du dessin au takeoff approuvé","Chaque import est une exécution immuable et réversible ; rien n'est écrasé sans diff",b)

# 4 Length breakdown
W,H=1600,720
segs=[("Segment S1","12,400 m","mesuré · synthetic.dxf#S1",12.4,"#3B5BA9"),("Segment S2","6,000 m","mesuré · synthetic.dxf#S2",6.0,"#5B7BC9"),
("Montée verticale V1","6,000 m","règle approuvée · rév. 1",6.0,"#9A6B00"),("Mou SL1","1,500 m","règle approuvée · rév. 1",1.5,"#C99A2E")]
b=""
sc=48; x=60; y=190
for n,v,src,l,col in segs:
    w=l*sc
    b+=f'<rect x="{x}" y="{y}" width="{w-3}" height="80" rx="6" fill="{col}"/>'
    if w>150:
        b+=f'<text x="{x+12}" y="{y+34}" font-size="17" font-weight="700" fill="#fff">{esc(n)}</text><text x="{x+12}" y="{y+60}" font-size="16" fill="#fff">{v}</text>'
        ly=y+140; lab=src
    else:
        b+=f'<text x="{x+w/2}" y="{y+48}" font-size="15" font-weight="700" fill="#fff" text-anchor="middle">SL1</text>'
        ly=y+165; lab=n+" "+v+" · "+src
    b+=f'<line x1="{x+w/2}" y1="{y+80}" x2="{x+w/2}" y2="{ly-20}" stroke="{LINE}" stroke-width="1.5"/><text x="{x+w/2}" y="{ly}" font-size="14" fill="{MUTED}" text-anchor="middle">{esc(lab)}</text>'
    x+=w
b+=f'<text x="60" y="{y-50}" font-size="17" fill="{INK}">Exemple réel du moteur : tracé synthétique R-001 (fixture resolved.json)</text>'
b+=f'<line x1="60" y1="{y-20}" x2="{60+18.4*sc}" y2="{y-20}" stroke="#3B5BA9" stroke-width="3"/><text x="{60+9.2*sc}" y="{y-28}" font-size="15" font-weight="700" fill="#3B5BA9" text-anchor="middle">chemin mesuré 18,400 m</text>'
b+=f'<line x1="{60+18.4*sc}" y1="{y-20}" x2="{60+25.9*sc}" y2="{y-20}" stroke="#9A6B00" stroke-width="3"/><text x="{60+22.15*sc}" y="{y-28}" font-size="15" font-weight="700" fill="#9A6B00" text-anchor="middle">règles 7,500 m</text>'
ex=60+25.9*sc
b+=f'<line x1="{ex}" y1="{y-10}" x2="{ex}" y2="{y+100}" stroke="{INK}" stroke-width="3"/><text x="{ex+12}" y="{y+40}" font-size="20" font-weight="800" fill="{INK}">requis</text><text x="{ex+12}" y="{y+66}" font-size="20" font-weight="800" fill="{INK}">25,900 m</text>'
sx=60+30*sc
b+=f'<rect x="{60}" y="{y+190}" width="{30*sc}" height="40" rx="6" fill="none" stroke="#1E7B3A" stroke-width="3"/><text x="{70}" y="{y+217}" font-size="17" font-weight="700" fill="#1E7B3A">Longueur de stock choisie : 30,000 m · catalogue CAT-2026-01 · politique « plus petite longueur ≥ requise »</text>'
b+=box(60,480,700,190,"Règles du moteur","requis = Σ segments mesurés + pentes verticales\n        + mou + boucles de service + allocations\nChaque terme est nommé, sourcé et approuvé.\nAucun multiplicateur caché « d'expérience ».","done",fs=20)
b+=box(800,480,740,190,"Quand une preuve manque","Segment non mesuré → ligne NON RÉSOLUE (R-002)\nCatalogue invalide → stock NON RÉSOLU (R-003)\nAucune estimation, aucune valeur par défaut :\nle réviseur voit exactement ce qui manque.","block",fs=20,badge=False)
page("cablepath-diagram-4-calcul-explicable",W,H,"4 · Une longueur explicable","Comment chaque longueur de câble se décompose — c'est ce que le réviseur verra pour chaque ligne",b)
print("ok")
