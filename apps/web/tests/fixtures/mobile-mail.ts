import type { Page } from '@playwright/test'

export const folderPicker = (page: Page) =>
  page.getByRole('button', { name: /^Choose folder,/ })
export async function chooseMobileFolder(page: Page, name: string) {
  await folderPicker(page).click()
  await page.getByRole('menuitemradio', { name, exact: true }).click()
}
export async function mobileInboxAction(page: Page, name: string) {
  await page.getByRole('button', { name: 'Inbox actions', exact: true }).click()
  await page.getByRole('menuitem', { name, exact: true }).click()
}
