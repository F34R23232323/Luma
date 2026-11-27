import {test,expect} from '@playwright/test';
import fs from 'node:fs';
const admin=JSON.parse(fs.readFileSync('../.data/test-account.json','utf8'));
const origin=process.env.TEST_WEB_URL||'http://localhost:13001';
test('offline helper caches only its public status page and never private image bytes',async({page,context})=>{
  test.setTimeout(60000);page.setDefaultTimeout(12000);
  await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:admin});await page.goto('/');await page.getByRole('button',{name:'Settings',exact:true}).click();
  const toggle=page.getByRole('switch',{name:'Offline connection page'});await toggle.click();await expect(toggle).toHaveAttribute('aria-checked','true');await page.reload();
  await expect.poll(()=>page.evaluate(()=>!!navigator.serviceWorker.controller)).toBeTruthy();
  const cached=await page.evaluate(async()=>{const keys=await caches.keys();return(await Promise.all(keys.filter(k=>k.startsWith('luma-offline-')).map(async k=>(await(await caches.open(k)).keys()).map(r=>new URL(r.url).pathname)))).flat();});expect(cached).toEqual(['/offline.html']);
  await context.setOffline(true);await page.goto('/offline-test-library');await expect(page.getByRole('heading',{name:'Your space is still here.'})).toBeVisible();
  const imageResult=await page.evaluate(async()=>{try{await fetch('/i/private-image.png');return 'unexpected response';}catch{return 'network unavailable';}});expect(imageResult).toBe('network unavailable');
  await page.screenshot({path:'../test-results/offline-desktop.png',animations:'disabled'});await context.setOffline(false);await page.goto('/');await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('switch',{name:'Offline connection page'}).click();await expect(page.getByRole('switch',{name:'Offline connection page'})).toHaveAttribute('aria-checked','false');
  expect(await page.evaluate(async()=>(await caches.keys()).filter(k=>k.startsWith('luma-offline-')))).toEqual([]);
});
