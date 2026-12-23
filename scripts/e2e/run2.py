from flow import *
from selenium.webdriver.support.ui import Select
d=connect()
def sel_row(rid):
    for r in d.find_elements(By.CSS_SELECTOR,f'tr[data-route-row="{rid}"]'):
        d.execute_script("arguments[0].scrollIntoView({block:'center'}); arguments[0].click();", r); time.sleep(0.8); return
    raise Exception("no row "+rid)
def jc(e):
    d.execute_script("arguments[0].scrollIntoView({block:'center'}); arguments[0].click();", e); time.sleep(0.3)
def setsel(e,v):
    d.execute_script("const s=arguments[0]; s.value=arguments[1]; s.dispatchEvent(new Event('change',{bubbles:true}));", e, v)
try:
    nav(d,"Projets")
    d.find_element(By.CSS_SELECTOR,".project-file .by-path > summary").click(); typ(tid(d,"project-path"),PROJ); tid(d,"project-path-open").click(); time.sleep(2)
    log("reopened rows", rows(d) if False else "", alerts(d))
    nav(d,"Réglages"); time.sleep(0.5); tid(d,"set-tab-2").click()
    typ(tid(d,"inv-path"),O+"/ProductList.csv"); tid(d,"inv-preview").click(); time.sleep(1)
    tid(d,"inv-apply").click(); time.sleep(1.2); log("inventory", tid(d,"inv-applied").text[:120], alerts(d))
    tid(d,"set-tab-1").click(); typ(tid(d,"slack-pct"),"10"); typ(tid(d,"slack-min"),"3'"); typ(tid(d,"slack-max"),"15'")
    typ(tid(d,"slack-approver"),"TD"); tid(d,"slack-save").click(); time.sleep(1.2)
    log("slack", tid(d,"slack-table").text.replace("\n"," | ")[:300], alerts(d)); shot(d,"settings")
    tid(d,"set-tab-2").click(); typ(tid(d,"sheet-path"),O+"/pull.csv"); tid(d,"sheet-preview").click(); time.sleep(1)
    log("sheet review", tid(d,"sheet-review").text.replace("\n"," | ")[:400]); shot(d,"sheet-review")
    tid(d,"sheet-apply").click(); time.sleep(1.2); log("sheet applied", alerts(d))
    nav(d,"Plans"); time.sleep(0.8)
    log("rows", rows(d))
    for rid,fam in [("C-001","XLR3"),("C-002","XLR3"),("C-003","SDI")]:
        sel_row(rid); setsel(tid(d,"rd-cable-type"),fam); time.sleep(1.2)
    sel_row("C-003"); n=tid(d,"rd-notes"); d.execute_script("arguments[0].scrollIntoView({block:'center'})", n); typ(n,"via passerelle nord"); n.send_keys(Keys.ENTER); time.sleep(1.2)
    shot(d,"typed")
    sel_row("SPK-L-01"); jc(tid(d,"trace-planned")); time.sleep(0.5)
    snap(d,"b:48"); snap(d,"b:4C"); jc(tid(d,"finish-trace")); time.sleep(1.5)
    log("after trace planned", alerts(d)); shot(d,"trace-planned")
    sel_row("C-001"); log("details C-001", tid(d,"route-details").text.replace("\n"," | ")[:700])
    shot(d,"joined")
    nav(d,"Rapports"); time.sleep(0.6)
    for t in ["export-csv","export-xlsx","export-pdf"]:
        jc(tid(d,t)); time.sleep(1.5)
        log(t, tid(d,"export-result").text.replace("\n"," | "), alerts(d))
    shot(d,"exported")
finally:
    open(f"/tmp/cpav-e2e/{RUN}/page2.txt","w").write(d.find_element(By.TAG_NAME,"body").text)
    d.quit()
