import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAHgAAABQCAIAAABd+SbeAAAAzElEQVR4nO3QQRHAIADAMMDjHKATbVOx8liioNf57DP43rod8BdGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOjIC/rhAhfxj1+6AAAAAElFTkSuQmCC',
  'base64'
);

test('saved library filters, ratings and an owned profile picture work across reloads', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Library browser',
    email: `library-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  expect(
    (await request.post('/api/v1/admin/users', { headers: { Origin: origin }, data: creds })).ok()
  ).toBeTruthy();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    expect(
      (
        await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds })
      ).ok()
    ).toBeTruthy();
    let first = '';
    for (const name of ['Design study', 'Archive study']) {
      const uploaded = await page.request.post('/api/v1/upload', {
        headers: { Origin: origin },
        multipart: {
          file: { name: `${name}.png`, mimeType: 'image/png', buffer: png },
          visibility: 'private'
        }
      });
      expect(uploaded.ok()).toBeTruthy();
      const image = await uploaded.json();
      if (!first) first = image.id;
      expect(
        (
          await page.request.patch(`/api/v1/images/${image.id}`, {
            headers: { Origin: origin },
            data: {
              title: name,
              tags: [name.startsWith('Design') ? 'work/design' : 'archive'],
              rating: name.startsWith('Design') ? 5 : 1
            }
          })
        ).ok()
      ).toBeTruthy();
    }
    await page.goto('/');
    await expect(
      page.getByRole('button', { name: 'Open Design study', exact: true })
    ).toBeVisible();
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
    await chooseOption(page.getByRole('combobox', { name: 'Tag', exact: true }), 'work/design');
    await chooseOption(page
      .getByRole('combobox', { name: 'Minimum rating', exact: true }), { label: '4 stars' });
    await expect(page.getByRole('button', { name: 'Open Archive study', exact: true })).toHaveCount(
      0
    );
    await page.getByRole('button', { name: 'Square grid view' }).click();
    await page.getByRole('button', { name: /Saved views/ }).click();
    await page.getByLabel('View name').fill('Design favourites');
    await page.getByRole('button', { name: 'Save view', exact: true }).click();
    await expect(page.getByText('View saved', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Close dialog' }).click();
    await page.getByRole('button', { name: 'Clear filters', exact: true }).click();
    await expect(
      page.getByRole('button', { name: 'Open Archive study', exact: true })
    ).toBeVisible();
    await page.getByRole('button', { name: /Saved views/ }).click();
    await page.getByRole('button', { name: 'Design favourites grid', exact: true }).click();
    await expect(page.getByRole('combobox', { name: 'Tag', exact: true })).toContainText(
      'work/design'
    );
    await expect(page.getByRole('button', { name: 'Open Archive study', exact: true })).toHaveCount(
      0
    );
    await expect(page.getByRole('combobox', { name: 'Tag', exact: true })).toHaveCSS(
      'background-repeat',
      'no-repeat'
    );
    await page.screenshot({
      path: '../test-results/library-filters-desktop.png',
      fullPage: true,
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/library-filters-mobile.png',
      fullPage: true,
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.getByRole('button', { name: 'Open Design study', exact: true }).click();
    await page.getByRole('button', { name: 'Details', exact: true }).click();
    await page.getByRole('button', { name: 'Rate 4 stars' }).click();
    await expect(page.getByRole('button', { name: 'Rate 4 stars' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    await page.getByRole('button', { name: 'Pin image', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Pinned', exact: true })).toBeVisible();
    const actual = await (await page.request.get(`/api/v1/images/${first}`)).json();
    expect(actual.rating).toBe(4);
    expect(actual.pinned).toBe(true);
    await page.getByRole('button', { name: 'Close image viewer' }).click();
    await page.getByRole('button', { name: 'Account settings', exact: true }).click();
    await page.getByRole('button', { name: 'Edit profile', exact: true }).click();
    await page
      .getByRole('button', { name: 'Use Design study as profile picture', exact: true })
      .click();
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Save profile', exact: true })
      .click();
    await expect
      .poll(() =>
        page
          .locator('.account-avatar img')
          .evaluate((image: HTMLImageElement) => image.naturalWidth)
      )
      .toBeGreaterThan(0);
    await page.reload();
    await expect(page.locator('.account-avatar img')).toHaveAttribute('src', `/t/${first}.webp`);
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    await page.request.delete('/api/v1/account', {
      headers: { Origin: origin },
      data: { confirmation: creds.email, password: creds.password }
    });
  }
});
