"""Run with Python playwright and system Chromium installed. Uses local fixture only."""
from pathlib import Path
import os, subprocess, sys, time, urllib.request
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]
port=8765
server=subprocess.Popen([sys.executable,'-m','http.server',str(port),'--bind','127.0.0.1'],cwd=root,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        try: urllib.request.urlopen(f'http://127.0.0.1:{port}/frontend/',timeout=1).close();break
        except OSError: time.sleep(.1)
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=os.environ.get('CHROMIUM','/usr/bin/chromium'),args=['--no-sandbox'])
        page=browser.new_page(viewport={'width':1440,'height':1000}); errors=[]; page.on('pageerror',lambda e:errors.append(str(e)))
        page.on('dialog',lambda d:d.accept()); page.goto(f'http://127.0.0.1:{port}/frontend/');page.get_by_role('heading',name='My home').wait_for();page.get_by_role('button',name='Submit gifted deposit declaration').click();page.select_option('#role','seller');assert page.get_by_text('Gifted deposit declaration',exact=True).count()==0
        page.select_option('#role','buyer-firm');page.get_by_role('button',name='Run legal document analysis').click();page.get_by_text('Missing extension certificate',exact=True).wait_for();page.get_by_role('button',name='Open evidence').first.click();page.locator('#doc-content').get_by_text('FICTIONAL DEMO ONLY',exact=False).wait_for();page.get_by_role('button',name='Close').click();page.screenshot(path=str(root/'tests'/'desktop-preview.png'),full_page=True)
        for role in ['seller-firm','estate-agent','explorer','buyer','seller']:page.select_option('#role',role)
        page.select_option('#role','explorer');page.get_by_role('button',name='Autoplay remaining fixture').click();page.get_by_text('Registration submitted',exact=True).wait_for();page.reload();page.get_by_text('Registration submitted',exact=True).wait_for();page.select_option('#scenario','fraud');page.select_option('#role','explorer');page.get_by_role('button',name='Autoplay remaining fixture').click();page.select_option('#role','seller-firm');page.get_by_text('Suspicious payment instruction detected.',exact=False).wait_for();page.get_by_role('button',name='Record independent verification (fixture)').click();page.select_option('#role','explorer');page.get_by_role('button',name='Autoplay remaining fixture').click();page.get_by_text('Registration submitted',exact=True).wait_for();page.set_viewport_size({'width':390,'height':844});page.select_option('#role','buyer');page.screenshot(path=str(root/'tests'/'mobile-preview.png'),full_page=True);assert page.evaluate('document.documentElement.scrollWidth <= innerWidth');assert not errors, errors;browser.close();print('Browser smoke: PASS (roles, evidence, autoplay, reload, fraud gate, mobile width)')
finally: server.terminate();server.wait(timeout=5)
