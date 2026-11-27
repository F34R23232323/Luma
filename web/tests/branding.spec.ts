import { chooseOption } from './dropdown';
import {test,expect} from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin=JSON.parse(fs.readFileSync('../.data/test-account.json','utf8'));
const origin=process.env.TEST_WEB_URL||'http://localhost:13001';
test('branding publishes real assets, loads a custom font and escapes public text',async({page,request,browser})=>{
  page.setDefaultTimeout(12000);
  await request.post('/api/v1/auth/login',{headers:{Origin:origin},data:admin});
  const original=(await(await request.get('/api/v1/admin/branding')).json()).branding;
  const creds={name:'Branding browser',email:`brand-ui-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'admin'};
  expect((await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).ok()).toBeTruthy();
  await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});
  const assets:string[]=[];const visitor=await browser.newContext();const guest=await visitor.newPage();
  try{
    const uploaded=await page.request.post('/api/v1/upload?visibility=unlisted',{headers:{Origin:origin},multipart:{file:{name:'Branding example.png',mimeType:'image/png',buffer:fs.readFileSync('tests/fixtures/viewer.png')}}});expect(uploaded.ok()).toBeTruthy();const im=await uploaded.json();
    await page.goto('/');await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('button',{name:'Administration',exact:true}).click();
    await page.getByLabel('Application name',{exact:true}).fill('Northlight Studio');await page.getByLabel('Login branding heading',{exact:true}).fill('Stories, in focus.\nOwned by you.');await page.getByLabel('Application footer',{exact:true}).fill('<img src=x onerror="window.brandXss=true"> stays text');await page.getByLabel('Support URL',{exact:true}).fill('https://example.com/support');await chooseOption(page.getByLabel('Default application theme',{exact:true}), 'arctic');
    for(const kind of ['logo','favicon','font']){
      await page.getByLabel('Upload branding '+kind,{exact:true}).setInputFiles(kind==='font'?'node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2':'tests/fixtures/viewer.png');
      await expect.poll(()=>page.getByLabel('Branding '+kind,{exact:true}).inputValue()).toMatch(/^[0-9a-f-]{36}$/);assets.push(await page.getByLabel('Branding '+kind,{exact:true}).inputValue());
    }
    await page.getByRole('button',{name:'Save branding',exact:true}).click();await expect(page.getByText('Your application branding is live',{exact:true})).toBeVisible();
    await expect(page).toHaveTitle('Northlight Studio — Your visual space');await expect(page.locator('link[rel=icon]')).toHaveAttribute('href','/api/v1/brand-assets/'+assets[1]);
    await expect.poll(()=>page.evaluate(()=>Array.from(document.fonts).some(font=>font.family.replace(/["']/g,'')==='Luma Brand'&&font.status==='loaded'))).toBeTruthy();
    await guest.goto('/');await expect(guest.getByRole('heading',{name:'Stories, in focus. Owned by you.',exact:true})).toBeVisible();await expect(guest.getByRole('link',{name:'Support',exact:true})).toHaveAttribute('href','https://example.com/support');expect(await guest.evaluate(()=>Boolean((window as any).brandXss))).toBeFalsy();
    await guest.goto('/view/'+im.id);await expect(guest.locator('.brand img')).toHaveAttribute('src','/api/v1/brand-assets/'+assets[0]);await expect(guest.getByText('<img src=x onerror="window.brandXss=true"> stays text',{exact:true})).toBeVisible();expect(await guest.evaluate(()=>Boolean((window as any).brandXss))).toBeFalsy();
    const html=await(await visitor.request.get('/view/'+im.id)).text();expect(html).toContain('northlight studio');expect(html).not.toContain('<img src=x onerror=');
    await page.getByRole('heading',{name:'Application branding',exact:true}).scrollIntoViewIfNeeded();await page.screenshot({path:'../test-results/branding-desktop.png',animations:'disabled'});await page.setViewportSize({width:390,height:844});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();await page.getByRole('heading',{name:'Application branding',exact:true}).scrollIntoViewIfNeeded();await page.screenshot({path:'../test-results/branding-mobile.png',animations:'disabled'});
  }finally{
    await request.put('/api/v1/admin/branding',{headers:{Origin:origin},data:original});for(const id of assets)await request.delete('/api/v1/admin/branding/asset/'+id,{headers:{Origin:origin}});await visitor.close();await page.request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}});
  }
});
