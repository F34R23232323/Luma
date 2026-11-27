import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import fs from 'node:fs';
import crypto from 'node:crypto';
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
test('core account, library, viewer, settings and error screens meet automated WCAG checks', async ({ page, request }) => {
  test.setTimeout(180000); page.setDefaultTimeout(12000);
  const issues: unknown[] = [];
  const scan = async (screen: string) => {
    const result = await new AxeBuilder({ page }).withTags(['wcag2a','wcag2aa','wcag21aa','wcag22aa']).analyze();
    issues.push(...result.violations.map(v => ({ screen, id: v.id, impact: v.impact, description: v.help, nodes: v.nodes.map(n => ({ target:n.target, summary:n.failureSummary })) })));
  };
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/'); await expect(page.getByLabel('Email address')).toBeVisible(); await scan('Sign in');
  await request.post('/api/v1/auth/login', { headers:{Origin:origin},data:admin });
  const creds={name:'Accessibility fixture',email:`access-${crypto.randomBytes(6).toString('hex')}@example.test`,password:crypto.randomBytes(24).toString('hex'),role:'admin'};
  expect((await request.post('/api/v1/admin/users',{headers:{Origin:origin},data:creds})).ok()).toBeTruthy();
  try {
    await page.request.post('/api/v1/auth/login',{headers:{Origin:origin},data:creds});
    const uploaded=await page.request.post('/api/v1/upload?visibility=private',{headers:{Origin:origin},multipart:{file:{name:'accessible-image.png',mimeType:'image/png',buffer:fs.readFileSync('tests/fixtures/viewer.png')}}});expect(uploaded.ok()).toBeTruthy();
    await page.goto('/');await expect(page.getByRole('button',{name:'Open accessible-image',exact:true})).toBeVisible();await scan('Library');
    await page.getByRole('button',{name:'Open accessible-image',exact:true}).click();await expect(page.getByRole('heading',{name:'Make it your own'})).toBeVisible();await scan('Viewer');
    await page.keyboard.press('Escape');
    await page.getByRole('button',{name:'Settings',exact:true}).click();await expect(page.getByRole('button',{name:'Midnight',exact:true})).toBeVisible();await scan('Dark appearance');
    await page.getByRole('button',{name:'Light',exact:true}).click();await scan('Light appearance');
    await page.getByRole('button',{name:'Midnight',exact:true}).click();
    await page.getByRole('button',{name:'Administration',exact:true}).click();await expect(page.getByRole('heading',{name:'Application branding',exact:true})).toBeVisible();await scan('Administration');
    await page.setViewportSize({width:390,height:844});await scan('Mobile administration');
    await page.goto('/status/quota');await scan('Status');
    fs.mkdirSync('../test-results',{recursive:true});fs.writeFileSync('../test-results/accessibility-findings.json',JSON.stringify(issues,null,2));
    expect(issues).toEqual([]);
  } finally { await page.request.delete('/api/v1/account',{headers:{Origin:origin},data:{confirmation:creds.email,password:creds.password}}); }
});
