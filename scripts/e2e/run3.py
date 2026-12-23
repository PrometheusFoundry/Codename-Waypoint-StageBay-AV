from flow import *
d=connect()
try:
    nav(d,"Projets")
    d.find_element(By.CSS_SELECTOR,".project-file .by-path > summary").click(); typ(tid(d,"project-path"),PROJ); tid(d,"project-path-open").click(); time.sleep(2.5)
    nav(d,"Plans"); time.sleep(1)
    log("reopened rows", rows(d), alerts(d))
    body=d.find_element(By.TAG_NAME,"body").text
    for needle in ["via passerelle nord","100' 0\" + 50' 0\"","Inventaire","non tracé"]:
        log(needle, needle in body)
    nav(d,"Réglages"); time.sleep(0.6); tid(d,"set-tab-1").click()
    log("slack", tid(d,"slack-table").text.replace("\n"," | ")[:200])
    shot(d,"reopened-settings")
    nav(d,"Plans"); time.sleep(0.6); shot(d,"reopened-plan")
finally:
    open(f"/tmp/cpav-e2e/{RUN}/page3.txt","w").write(d.find_element(By.TAG_NAME,"body").text)
    d.quit()
