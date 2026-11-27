import { expect, type Locator } from '@playwright/test';

/** Exercise the visible menu while selecting options by their stable form value. */
export async function chooseOption(control: Locator, choice: string | { label: string }) {
  const label =
    typeof choice === 'string'
      ? await control.evaluate((element, value) => {
          const select = element.nextElementSibling as HTMLSelectElement;
          return Array.from(select.options)
            .find((option) => option.value === value)
            ?.textContent?.trim();
        }, choice)
      : choice.label;
  if (!label) throw new Error(`Dropdown option is unavailable: ${JSON.stringify(choice)}`);
  await control.click();
  const menu = control.page().locator(`[id="${await control.getAttribute('aria-controls')}"]`);
  await expect(menu).toBeVisible();
  await menu.getByRole('option', { name: label, exact: true }).click();
}
