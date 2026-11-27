import { chooseOption } from './dropdown';
import {test,expect} from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
import {execFileSync} from 'node:child_process';
const admin=JSON.parse(fs.readFileSync('../.data/test-account.json','utf8'));
const origin=process.env.TEST_WEB_URL||'http://localhost:13001';
test('public Explore requires consent, comments stay plain text, and collection links receive privately',async({page,request,browser})=>{
  test.setTimeout(80000);page.setDefaultTimeout(12000);
  await request.post('/api/v1/auth/login',{headers:{Origin:origin},data:admin});
  const original=(await(await request.get('/api/v1/admin/policy')).json()).policy;
  const creds={name:'Community browser',email:`community-ui-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'user'};
  expect((await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).ok()).toBeTruthy();
  expect((await request.patch('/api/v1/admin/policy',{headers:{Origin:origin},data:{...original,comments:true,explore:true,upload_requests:true}})).ok()).toBeTruthy();
  const visitor=await browser.newContext({baseURL:origin,viewport:{width:390,height:844}}),shared=await visitor.newPage();shared.setDefaultTimeout(12000);
  const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));shared.on('pageerror',e=>errors.push(e.message));
  await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});
  try{
    const im=await(await page.request.post('/api/v1/upload?visibility=unlisted',{headers:{Origin:origin},multipart:{file:{name:'A community perspective.png',mimeType:'image/png',buffer:fs.readFileSync('tests/fixtures/viewer.png')}}})).json();
    await page.goto('/');await page.getByRole('button',{name:'Open A community perspective',exact:true}).click();await page.getByRole('button',{name:'Share',exact:true}).click();
    await page.getByRole('switch',{name:'Allow comments on this image'}).click();
    const literal='<img src=x onerror=alert(1)> A thoughtful comment.';
    await page.getByLabel('Add a comment').fill(literal);await page.getByRole('button',{name:'Post comment',exact:true}).click();
    await expect(page.locator('.comments article').getByText(literal,{exact:true})).toBeVisible();expect(await page.locator('.comments article img').count()).toBe(0);
    await chooseOption(page.getByLabel('Image visibility'), 'public');await page.getByRole('checkbox',{name:'Include in public Explore when enabled'}).check();
    await shared.goto('/explore');await shared.getByLabel('Search public images').fill('A community perspective');await shared.getByRole('button',{name:'Search',exact:true}).click();
    await expect(shared.getByRole('link').filter({hasText:'A community perspective'})).toBeVisible();
    await shared.screenshot({path:'../test-results/explore-mobile.png',animations:'disabled'});
    await shared.getByRole('link').filter({hasText:'A community perspective'}).click();await expect(shared.locator('.comments article').getByText(literal,{exact:true})).toBeVisible();await expect(shared.getByRole('link',{name:/Sign in to comment/})).toBeVisible();
    expect(await shared.locator('.comments article img').count()).toBe(0);
    await page.goto('/');await page.getByRole('button',{name:'Upload requests',exact:true}).click();await page.getByRole('button',{name:'New upload request'}).click();
    let dialog=page.getByRole('dialog',{name:'Create an upload request'});await dialog.getByLabel('Request title').fill('Weekend contributions');await dialog.getByLabel('Instructions').fill('A private place for our project images.');await dialog.getByRole('button',{name:'Create request',exact:true}).click();
    dialog=page.getByRole('dialog',{name:'Your collection link'});const url=await dialog.getByLabel('Collection link',{exact:true}).inputValue();await dialog.getByRole('button',{name:'Close dialog'}).click();
    await shared.goto(url);await expect(shared.getByRole('heading',{name:'Weekend contributions'})).toBeVisible();
    await shared.getByLabel('Choose images to send').setInputFiles('tests/fixtures/viewer.png');await shared.getByRole('button',{name:'Send 1 image',exact:true}).click();await expect(shared.getByText('Received privately',{exact:true})).toBeVisible();
    expect(await shared.getByLabel('Direct image link').count()).toBe(0);await expect(shared.getByText(/1 of 50 images received/)).toBeVisible();
    expect(await shared.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();await shared.screenshot({path:'../test-results/collection-mobile.png',animations:'disabled'});
    const received=await(await page.request.get('/api/v1/images?source=request')).json();expect(received.images).toHaveLength(1);expect(received.images[0].visibility).toBe('private');expect((await visitor.request.get('/i/'+received.images[0].id+'.png')).status()).toBe(404);
    await page.reload();await page.getByRole('button',{name:'Upload requests',exact:true}).click();const card=page.locator('.request-card').filter({hasText:'Weekend contributions'});await expect(card.locator('.request-stats').first()).toContainText('1');
    await page.screenshot({path:'../test-results/requests-desktop.png',animations:'disabled'});await card.getByRole('button',{name:'Revoke',exact:true}).click();await page.getByRole('dialog',{name:'Revoke this upload request?'}).getByRole('button',{name:'Revoke request',exact:true}).click();await shared.reload();await expect(shared.getByRole('heading',{name:'This collection link is unavailable.'})).toBeVisible();
    await page.request.patch('/api/v1/images/'+im.id,{headers:{Origin:origin},data:{visibility:'private'}});await shared.goto('/explore');await shared.getByLabel('Search public images').fill('A community perspective');await shared.getByRole('button',{name:'Search',exact:true}).click();await expect(shared.getByText('No public images match your search.')).toBeVisible();expect(errors).toEqual([]);
  }finally{
    await request.patch('/api/v1/admin/policy',{headers:{Origin:origin},data:original});await visitor.close();expect((await page.request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}})).ok()).toBeTruthy();
  }
});
test('temporary guests get real links and can remove their image',async({page,request})=>{
  page.setDefaultTimeout(12000);await request.post('/api/v1/auth/login',{headers:{Origin:origin},data:admin});const original=(await(await request.get('/api/v1/admin/policy')).json()).policy;
  const creds={name:'Guest destination',email:`guest-ui-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'user'};const owner=(await(await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).json()).id;
  execFileSync('docker',['compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','redis','sh','-c',"redis-cli --scan --pattern 'public-guest*' | while read -r key; do redis-cli DEL \"$key\" >/dev/null; done"],{cwd:'..',stdio:'pipe'});
  expect((await request.patch('/api/v1/admin/policy',{headers:{Origin:origin},data:{...original,guest_uploads:true,guest_owner:owner,guest_max_bytes:1048576,guest_daily_limit:10}})).ok()).toBeTruthy();
  try{
    await page.goto('/guest');await page.getByLabel('Choose images to send').setInputFiles('tests/fixtures/viewer.png');await page.getByRole('button',{name:'Send 1 image',exact:true}).click();await expect(page.getByText('Ready to share',{exact:true})).toBeVisible();const url=await page.getByLabel('Direct image link').inputValue();expect((await page.request.get(url)).headers()['content-type']).toBe('image/png');
    await page.setViewportSize({width:390,height:844});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();await page.screenshot({path:'../test-results/guest-mobile.png',animations:'disabled'});
    await page.getByRole('button',{name:'Remove image',exact:true}).click();await expect(page.getByText('Removed',{exact:true})).toBeVisible();expect((await page.request.get(url)).status()).toBe(404);
  }finally{await request.patch('/api/v1/admin/policy',{headers:{Origin:origin},data:original});await request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});expect((await request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}})).ok()).toBeTruthy();}
});
