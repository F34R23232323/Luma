import {test,expect} from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin=JSON.parse(fs.readFileSync('../.data/test-account.json','utf8'));
const origin=process.env.TEST_WEB_URL||'http://localhost:13001';
test('all themes, system changes and individual visual preferences persist',async({page,request})=>{
  await request.post('/api/v1/auth/login',{headers:{Origin:origin},data:admin});
  const creds={name:'Theme browser',email:`themes-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'user'};
  expect((await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).ok()).toBeTruthy();
  try{
    await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});await page.goto('/');await page.getByRole('button',{name:'Settings',exact:true}).click();
    for(const [name,value]of [['Midnight','midnight'],['AMOLED Black','amoled'],['Arctic','arctic'],['Obsidian','obsidian'],['Aurora','aurora'],['Purple Glass','purple-glass'],['Ocean','ocean'],['Light','light']]){
      await page.getByRole('button',{name,exact:true}).click();await expect(page.locator('html')).toHaveAttribute('data-theme',value);
    }
    await page.getByRole('button',{name:'System Default',exact:true}).click();await page.emulateMedia({colorScheme:'light'});await expect(page.locator('html')).toHaveAttribute('data-theme','light');await page.emulateMedia({colorScheme:'dark'});await expect(page.locator('html')).toHaveAttribute('data-theme','midnight');
    await page.getByRole('button',{name:'Purple Glass',exact:true}).click();await page.getByLabel('Gallery spacing',{exact:true}).fill('30');await page.getByLabel('Interface transparency',{exact:true}).fill('35');await page.getByRole('button',{name:'Subtle',exact:true}).click();await page.getByRole('switch',{name:'Background effects',exact:true}).click();await page.getByRole('button',{name:'Save preferences',exact:true}).click();await expect(page.getByText('Your preferences are saved',{exact:true})).toBeVisible();
    await page.reload();await expect(page.locator('html')).toHaveAttribute('data-theme','purple-glass');await expect(page.locator('html')).toHaveAttribute('data-effects','off');await expect(page.locator('html')).toHaveAttribute('data-motion','subtle');
    const values=await page.evaluate(()=>{const s=getComputedStyle(document.documentElement);return[s.getPropertyValue('--gallery-gap'),s.getPropertyValue('--glass-opacity')];});expect(values).toEqual(['30px','65%']);
    await page.getByRole('button',{name:'Settings',exact:true}).click();await page.screenshot({path:'../test-results/appearance-desktop.png',animations:'disabled'});await page.setViewportSize({width:390,height:844});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();await page.screenshot({path:'../test-results/appearance-mobile.png',animations:'disabled'});
    await page.emulateMedia({reducedMotion:'reduce'});expect(await page.getByRole('button',{name:'Save preferences',exact:true}).evaluate(el=>parseFloat(getComputedStyle(el).transitionDuration))).toBeLessThan(.001);
  }finally{await page.request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}});}
});
