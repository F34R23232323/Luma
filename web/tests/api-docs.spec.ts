import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('API explorer reads the live library and sends a reviewed mutation', async ({ page, request }) => {
  page.setDefaultTimeout(10000);
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds={name:'API browser',email:`api-docs-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'user'};
  expect((await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).ok()).toBeTruthy();
  await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});
  const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
  try {
    await page.goto('/api-docs');
    await expect(page.locator('.request-heading h2')).toHaveText('/images');
    await page.getByLabel('Query parameters',{exact:true}).fill('limit=1');
    await page.getByRole('button',{name:'Send request',exact:true}).click();
    await expect(page.locator('.response h3')).toContainText('HTTP 200');
    expect(JSON.parse(await page.locator('.response pre').innerText()).images).toEqual([]);
    await page.getByLabel('Find an operation').fill('/folders');
    await page.locator('.operation-list button').filter({hasText:/^POST\s*\/folders$/}).click();
    await page.getByLabel('JSON request body').fill(JSON.stringify({name:'Created in the API explorer'}));
    await expect(page.getByRole('button',{name:'Send request',exact:true})).toBeDisabled();
    await page.getByRole('checkbox',{name:/I reviewed this request/}).check();
    await page.getByRole('button',{name:'Send request',exact:true}).click();
    await expect(page.locator('.response h3')).toContainText('HTTP 200');
    const folders=await (await page.request.get('/api/v1/folders')).json();
    expect(folders.some((f:{name:string})=>f.name==='Created in the API explorer')).toBeTruthy();
    await page.evaluate(()=>scrollTo(0,0));
    await page.screenshot({path:'../test-results/api-docs-desktop.png',animations:'disabled'});
    await page.setViewportSize({width:390,height:844});
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();
    await page.screenshot({path:'../test-results/api-docs-mobile.png',animations:'disabled'});
    expect(errors).toEqual([]);
  } finally {
    expect((await page.request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}})).ok()).toBeTruthy();
  }
});
