from flow import *
d=connect()
try:
    nav(d,"Projets")
    d.find_element(By.CSS_SELECTOR,".project-file .by-path > summary").click(); typ(tid(d,"project-path"),PROJ); tid(d,"project-path-new").click(); time.sleep(1.5)
    log("after create", alerts(d), tid(d,"active-project").text); shot(d,"project-created")
    # The path field is on the project page, under "Saisir l'emplacement du fichier".
    d.execute_script("document.querySelector('[data-testid=dxf-path]').closest('details').open = true")
    typ(tid(d,"dxf-path"),O+"/venue.dxf"); tid(d,"import-dxf").click(); time.sleep(2)
    nav(d,"Cable Path")
    log("after import", alerts(d)); shot(d,"drawing-imported")
    trace(d,"b:48","b:4C"); trace(d,"b:48","b:4F"); trace(d,"b:48","b:52")
    log("rows", rows(d), alerts(d)); shot(d,"traced")
finally:
    open("page1.txt","w").write(d.find_element(By.TAG_NAME,"body").text)
    d.quit()
