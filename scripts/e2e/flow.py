import sys, time, json
from selenium import webdriver
from selenium.webdriver.common.options import ArgOptions
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.remote.file_detector import UselessFileDetector
import os

APP="/home/user/stagebay/target/debug/cablepath-desktop-tauri"
O=os.environ.get("ORIGINALS","/tmp/cpav-e2e/originals")
RUN=os.environ.get("RUN","r1"); os.makedirs(f"/tmp/cpav-e2e/{RUN}/shots",exist_ok=True)
PROJ=f"/tmp/cpav-e2e/{RUN}/Salle 710.cablepath"
STEP=[0]
def connect():
    o=ArgOptions(); o.set_capability("tauri:options",{"application":APP}); o.set_capability("browserName","wry")
    d=webdriver.Remote(command_executor="http://127.0.0.1:4444",options=o); d.file_detector=UselessFileDetector(); d.set_window_size(1600,1000); time.sleep(2); return d
def shot(d,name):
    STEP[0]+=1; d.save_screenshot(f"/tmp/cpav-e2e/{RUN}/shots/{STEP[0]:02d}-{name}.png")
def tid(d,t,timeout=8):
    end=time.time()+timeout
    while time.time()<end:
        els=[e for e in d.find_elements(By.CSS_SELECTOR,f'[data-testid="{t}"]') if e.is_displayed()]
        if els: return els[0]
        time.sleep(0.2)
    raise Exception("missing testid "+t)
def btn(d,text,scope=None):
    xp=f'//button[normalize-space(.)="{text}" or contains(normalize-space(.),"{text}")]'
    for e in (scope or d).find_elements(By.XPATH,xp if scope is None else "."+xp):
        if e.is_displayed() and e.is_enabled(): return e
    raise Exception("no button "+text)
def typ(e,text):
    e.click(); e.send_keys(Keys.CONTROL,"a"); e.send_keys(Keys.DELETE); e.send_keys(text)
def nav(d,label):
    for e in d.find_elements(By.XPATH,f'//nav//*[self::button or self::a][contains(normalize-space(.),"{label}")]'):
        if e.is_displayed(): e.click(); time.sleep(0.6); return
    raise Exception("no nav "+label)
def alerts(d):
    return [e.text for e in d.find_elements(By.CSS_SELECTOR,'[role="alert"]') if e.is_displayed() and e.text.strip()]
def snap(d,sid):
    e=d.find_element(By.CSS_SELECTOR,f'[data-snap="{sid}"]')
    d.execute_script("""const e=arguments[0]; for (const t of ['pointerdown','mousedown','pointerup','mouseup','click']) e.dispatchEvent(new MouseEvent(t,{bubbles:true,cancelable:true,view:window}));""",e)
    time.sleep(0.3)
def trace(d,a,b):
    tid(d,"start-trace").click(); time.sleep(0.3)
    snap(d,a); snap(d,b)
    tid(d,"finish-trace").click(); time.sleep(1.2)
def rows(d):
    # The dock opens on the tracks; the rows are on its table tab.
    for t in d.find_elements(By.CSS_SELECTOR,'[data-testid="bottom-tab-schedule"]'): t.click(); time.sleep(0.3)
    return [r.get_attribute("data-route-row") for r in d.find_elements(By.CSS_SELECTOR,"tr[data-route-row]") if r.is_displayed()]
def log(*a): print(*a, flush=True)
